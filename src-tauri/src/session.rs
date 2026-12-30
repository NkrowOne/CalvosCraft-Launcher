//! Whether the server is going to accept a Microsoft session, before opening the game.
//!
//! A session can be in date and still not work. The case that brought this here is a session that does not say
//! which player it belongs to: Realms answers «Claims must have exactly 1 profile in Mco auth token». The profile
//! exists, and asking for it works, but the server does not find it.

use crate::config::Account;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use reqwest::{Client, StatusCode};
use serde_json::Value;
use std::collections::BTreeSet;
use std::time::Duration;
use uuid::Uuid;

const JOIN_URL: &str = "https://sessionserver.mojang.com/session/minecraft/join";
const PROFILE_URL: &str = "https://api.minecraftservices.com/minecraft/profile";
const LIMIT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Withdrawn, or damaged
    Session,
    NoProfile,
    /// The privacy settings of Xbox do not allow playing with others
    Multiplayer,
    Banned,
}

impl Refusal {
    pub fn renewable(self) -> bool {
        matches!(self, Refusal::Session | Refusal::NoProfile)
    }

    pub fn message(self) -> &'static str {
        match self {
            Refusal::Session => "Minecraft no acepta la sesión de Microsoft.\nConecta la cuenta de nuevo.",
            Refusal::NoProfile => {
                "Tu cuenta de Microsoft no tiene un perfil de Minecraft Java.\nElige tu nombre de jugador en minecraft.net y conecta la cuenta de nuevo."
            }
            Refusal::Multiplayer => {
                "Tu cuenta de Microsoft no permite jugar en línea.\nActiva el modo multijugador en la configuración de privacidad de Xbox."
            }
            Refusal::Banned => "Minecraft ha suspendido el acceso de esta cuenta al modo multijugador.\nConsulta el motivo en minecraft.net.",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Accepted,
    Refused(Refusal),
    /// Without an answer the game opens: a fault in the check must not prevent playing
    Unknown,
}

impl Answer {
    pub fn refusal(self) -> Option<Refusal> {
        match self {
            Answer::Refused(r) => Some(r),
            _ => None,
        }
    }
}

pub struct Found {
    pub answer: Answer,
    pub has_profile: bool,
    pub name: Option<String>,
}

impl Found {
    /// The server looks for the player by name, and the name may have changed since the session began.
    pub fn with_name(self, mut account: Account) -> Account {
        if let Some(name) = self.name {
            account.username = name;
        }
        account
    }
}

/// Whether the session says that it belongs to that player, and to no other. Minecraft does not document
/// what its sessions contain, so one that cannot be read is given as good.
fn has_profile(token: &str, uuid: &str) -> bool {
    let claims = token
        .split('.')
        .nth(1)
        .and_then(|part| URL_SAFE_NO_PAD.decode(part.trim_end_matches('=')).ok())
        .and_then(|raw| serde_json::from_slice::<Value>(&raw).ok());
    let Some(claims) = claims else {
        return true;
    };
    let listed = claims["pfd"].as_array().into_iter().flatten().filter(|p| p["type"] == "mc").map(|p| &p["id"]);
    let ids: BTreeSet<Uuid> =
        listed.chain([&claims["profiles"]["mc"]]).filter_map(|id| Uuid::parse_str(id.as_str()?).ok()).collect();
    ids.len() == 1 && Uuid::parse_str(uuid).is_ok_and(|own| ids.contains(&own))
}

pub async fn check(client: &Client, account: &Account) -> Found {
    check_at(client, account, JOIN_URL, PROFILE_URL).await
}

async fn check_at(client: &Client, account: &Account, join_url: &str, profile_url: &str) -> Found {
    let token = account.access_token.as_deref().unwrap_or_default();
    let (joined, (profile, name)) =
        tokio::join!(try_join(client, join_url, token, &account.uuid), ask_profile(client, profile_url, token));
    let answer = match (joined, profile) {
        (Answer::Refused(r), _) if !r.renewable() => joined,
        (_, Answer::Refused(_)) => profile,
        _ => joined,
    };
    Found { answer, has_profile: has_profile(token, &account.uuid), name }
}

/// The same question the game asks when it enters a server. The name of the server is invented
/// each time, so nobody else can use the answer.
async fn try_join(client: &Client, url: &str, token: &str, uuid: &str) -> Answer {
    let body = serde_json::json!({
        "accessToken": token,
        "selectedProfile": uuid.replace('-', ""),
        "serverId": Uuid::new_v4().simple().to_string(),
    });
    let Ok(resp) = client.post(url).json(&body).timeout(LIMIT).send().await else {
        return Answer::Unknown;
    };
    match resp.status() {
        s if s.is_success() => Answer::Accepted,
        StatusCode::BAD_REQUEST | StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN | StatusCode::NOT_FOUND => {
            // Only what comes from Minecraft counts: a proxy or a firewall also answers 403, with a page
            let Ok(body) = resp.json::<Value>().await else {
                return Answer::Unknown;
            };
            match body["error"].as_str() {
                Some("InsufficientPrivilegesException") => Answer::Refused(Refusal::Multiplayer),
                Some("UserBannedException") => Answer::Refused(Refusal::Banned),
                Some(_) => Answer::Refused(Refusal::Session),
                None => Answer::Unknown,
            }
        }
        _ => Answer::Unknown,
    }
}

async fn ask_profile(client: &Client, url: &str, token: &str) -> (Answer, Option<String>) {
    let Ok(resp) = client.get(url).bearer_auth(token).timeout(LIMIT).send().await else {
        return (Answer::Unknown, None);
    };
    match resp.status() {
        s if s.is_success() => {
            let name = resp.json::<Value>().await.ok().and_then(|p| p["name"].as_str().map(String::from));
            (Answer::Accepted, name)
        }
        StatusCode::UNAUTHORIZED => (Answer::Refused(Refusal::Session), None),
        StatusCode::NOT_FOUND => (Answer::Refused(Refusal::NoProfile), None),
        _ => (Answer::Unknown, None),
    }
}

/// A pretend Minecraft: answers each request in order, and only at the expected address.
#[cfg(test)]
pub async fn answering(answers: Vec<(&'static str, u16, &'static str)>) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        for (path, status, body) in answers {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = [0u8; 8192];
            let read = socket.read(&mut request).await.unwrap();
            let asked = String::from_utf8_lossy(&request[..read]).split(' ').nth(1).unwrap_or_default().to_string();
            assert_eq!(asked, path);
            let head = format!("HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len());
            socket.write_all((head + body).as_bytes()).await.unwrap();
        }
    });
    url
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{AccountAction, AccountKind};

    const OWN: &str = "00000000-0000-3000-8000-000000000001";
    const OTHER: &str = "00000000-0000-3000-8000-000000000002";

    fn token(claims: Value) -> String {
        format!("e30.{}.firma", URL_SAFE_NO_PAD.encode(claims.to_string()))
    }

    #[test]
    fn a_session_must_belong_to_exactly_one_player() {
        let pfd = |ids: &[&str]| ids.iter().map(|id| serde_json::json!({"type": "mc", "id": id, "name": "Calvo"})).collect::<Vec<_>>();
        for (claims, good) in [
            (serde_json::json!({"profiles": {"mc": OWN}, "pfd": pfd(&[OWN])}), true),
            (serde_json::json!({"pfd": pfd(&[OWN])}), true),
            (serde_json::json!({"profiles": {"mc": OWN.replace('-', "")}}), true),
            (serde_json::json!({"xuid": "1", "exp": 9}), false),
            (serde_json::json!({"profiles": {}, "pfd": []}), false),
            (serde_json::json!({"pfd": pfd(&[OTHER])}), false),
            (serde_json::json!({"pfd": pfd(&[OWN, OTHER])}), false),
        ] {
            assert_eq!(has_profile(&token(claims.clone()), OWN), good, "{claims}");
        }
        assert!(has_profile("una-sesion-que-no-se-puede-leer", OWN) && has_profile("a.%%.c", OWN));
    }

    #[tokio::test]
    async fn the_answer_of_minecraft_decides() {
        const NAME: &str = r#"{"name":"CalvoNuevo"}"#;
        const FORBIDDEN: &str = r#"{"error":"ForbiddenOperationException","path":"/session/minecraft/join"}"#;
        let mut account = crate::auth::create_calvos_account("CalvoViejo".into(), "1234".into(), AccountAction::Login).unwrap();
        account.kind = AccountKind::Microsoft;
        account.uuid = OWN.into();
        account.access_token = Some(token(serde_json::json!({"profiles": {"mc": OWN}})));
        let client = Client::builder().no_proxy().build().unwrap();
        for (join, profile, expected) in [
            ((204, ""), (200, NAME), Answer::Accepted),
            ((403, FORBIDDEN), (200, NAME), Answer::Refused(Refusal::Session)),
            ((403, r#"{"error":"InsufficientPrivilegesException"}"#), (200, NAME), Answer::Refused(Refusal::Multiplayer)),
            ((403, r#"{"error":"UserBannedException"}"#), (401, ""), Answer::Refused(Refusal::Banned)),
            ((403, FORBIDDEN), (404, ""), Answer::Refused(Refusal::NoProfile)),
            ((404, r#"{"error":"NotFoundException","errorMessage":"Profile not found"}"#), (200, NAME), Answer::Refused(Refusal::Session)),
            ((403, "<html>Bloqueado</html>"), (403, "<html>"), Answer::Unknown),
            ((429, ""), (429, ""), Answer::Unknown),
            ((503, ""), (401, ""), Answer::Refused(Refusal::Session)),
        ] {
            let (join_url, profile_url) = (answering(vec![("/", join.0, join.1)]).await, answering(vec![("/", profile.0, profile.1)]).await);
            let found = check_at(&client, &account, &join_url, &profile_url).await;
            assert_eq!(found.answer, expected, "{join:?} {profile:?}");
            assert!(found.has_profile);
            if profile.0 == 200 {
                assert_eq!(found.with_name(account.clone()).username, "CalvoNuevo");
            }
        }
        // Without a connection the game opens anyway
        let found = check_at(&client, &account, "http://127.0.0.1:1", "http://127.0.0.1:1").await;
        assert_eq!(found.answer, Answer::Unknown);
    }
}
