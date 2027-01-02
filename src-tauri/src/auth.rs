use crate::config::{Account, AccountAction, AccountIssue, AccountKind, LauncherData, SkinInfo, MICROSOFT_CLIENT_ID};
use crate::net::write_atomic;
use crate::session::{self, Answer, Found};
use chrono::Utc;
use md5::{Digest, Md5};
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// Computes Minecraft's exact offline UUIDv3 for `OfflinePlayer:<username>`
pub fn offline_uuid(username: &str) -> String {
    let mut hasher = Md5::new();
    hasher.update(format!("OfflinePlayer:{username}").as_bytes());
    let mut bytes: [u8; 16] = hasher.finalize().into();
    bytes[6] = (bytes[6] & 0x0f) | 0x30; // version 3
    bytes[8] = (bytes[8] & 0x3f) | 0x80; // variant RFC 4122
    Uuid::from_bytes(bytes).hyphenated().to_string()
}

pub fn validate_username(username: &str) -> Result<(), String> {
    let len = username.len();
    if !(3..=16).contains(&len) {
        return Err("El nombre debe tener entre 3 y 16 caracteres.".into());
    }
    if !username
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err("El nombre solo puede contener letras, números y guion bajo (_).".into());
    }
    Ok(())
}

/// Same limits as the server, which counts characters as Java and the browser do: in UTF-16.
pub fn validate_password(password: &str) -> Result<(), String> {
    if (4..=64).contains(&password.encode_utf16().count()) {
        Ok(())
    } else {
        Err("La contraseña debe tener entre 4 y 64 caracteres.".into())
    }
}

/// The server asks the owner of an official name for their Microsoft session, so nobody else can use it.
pub async fn reject_official_name(client: &Client, username: &str, action: AccountAction) -> Result<(), String> {
    let otherwise = match action {
        AccountAction::Login => "comprueba que el nombre esté bien escrito",
        AccountAction::Register => "elige otro nombre",
    };
    let url = format!("https://api.minecraftservices.com/minecraft/profile/lookup/name/{username}");
    match client.get(url).send().await {
        Ok(resp) if resp.status().is_success() => Err(format!(
            "«{username}» es el nombre de una cuenta oficial de Minecraft. Si es la tuya, usa la cuenta de Microsoft. En caso contrario, {otherwise}."
        )),
        _ => Ok(()), // If Mojang does not answer, the server decides
    }
}

pub fn create_calvos_account(username: String, password: String, action: AccountAction) -> Result<Account, String> {
    validate_username(&username)?;
    validate_password(&password)?;
    Ok(Account {
        id: Uuid::new_v4().to_string(),
        uuid: offline_uuid(&username),
        username,
        kind: AccountKind::CalvosCraft,
        password: Some(password),
        action: Some(action),
        issue: None,
        access_token: None,
        refresh_token: None,
        expires_at: None,
        friends_key: None,
        skin: SkinInfo::default(),
    })
}

/// Ephemeral session file read and immediately deleted by the CalvosCraft client mod
/// so offline accounts authenticate seamlessly without typing `/login` and sync their skin.
/// It carries the password in clear, so the launcher also removes it: see `clear_launch_session`.
#[derive(Debug, Serialize)]
struct LaunchSessionPayload {
    auth_mode: String,
    username: String,
    password: Option<String>,
    /// So that a misspelt name does not become a new account
    account_action: Option<AccountAction>,
    skin_source: String,
    skin_url: Option<String>,
    skin_nick: Option<String>,
    skin_variant: String,
    /// Whether the launcher comes back when the game ends, and so it can offer «Actualizar y volver a entrar»: see `take_reopen`
    reopens: bool,
}

pub fn launch_session_path(game_dir: &Path) -> PathBuf {
    game_dir.join(".calvoscraft-launcher").join("launch-session.json")
}

/// If the server has not accepted the account, the mod leaves a note with the reason and the name. Forgetting
/// a wrong password makes the launcher ask for it again instead of using up the player's attempts.
pub fn note_rejection(game_dir: &Path, data: &mut LauncherData) -> bool {
    let path = launch_session_path(game_dir).with_file_name("launch-result.json");
    let Ok(raw) = fs::read(&path) else {
        return false;
    };
    let _ = fs::remove_file(&path);
    let Ok(result) = serde_json::from_slice::<HashMap<AccountIssue, String>>(&raw) else {
        return false;
    };
    let mut changed = false;
    for (issue, username) in result {
        let Some(i) = position_of(data, &username) else {
            continue;
        };
        let account = &mut data.accounts[i];
        account.issue = Some(issue);
        if issue != AccountIssue::NoAccount {
            account.password = None;
        }
        changed = true;
    }
    changed
}

/// If the player closed the game to get a new modpack, the mod leaves a note to open it again. It counts only once,
/// and not if it is from another day: the launcher could have been closed.
pub fn take_reopen(game_dir: &Path) -> bool {
    let path = launch_session_path(game_dir).with_file_name("reopen");
    let recent = fs::metadata(&path)
        .and_then(|m| m.modified())
        .is_ok_and(|at| at.elapsed().is_ok_and(|age| age.as_secs() < 300));
    let _ = fs::remove_file(&path);
    recent
}

pub fn position_of(data: &LauncherData, username: &str) -> Option<usize> {
    data.accounts
        .iter()
        .position(|a| a.kind == AccountKind::CalvosCraft && a.username.eq_ignore_ascii_case(username))
}

/// Saves an account and leaves it in use. If it corrects one that was already here, or has its same name,
/// that one takes the new details and keeps its skin.
pub fn keep_account(data: &mut LauncherData, new: Account, replaces: Option<&str>) -> Result<(), String> {
    let corrected = replaces.and_then(|id| data.accounts.iter().position(|a| a.id == id && a.kind == AccountKind::CalvosCraft));
    let same_name = position_of(data, &new.username);
    if let Some(i) = same_name.filter(|_| new.action == Some(AccountAction::Register) && same_name != corrected) {
        if data.accounts[i].issue != Some(AccountIssue::NoAccount) {
            return Err(format!(
                "La cuenta «{}» ya está guardada en este ordenador. Elígela en la lista de cuentas.",
                data.accounts[i].username
            ));
        }
    }
    let id = match same_name.or(corrected) {
        Some(i) => {
            let account = &mut data.accounts[i];
            // The key belongs to a player, and with another name it is another one
            let friends_key = account.friends_key.take().filter(|_| account.username == new.username);
            *account = Account { id: account.id.clone(), skin: account.skin.clone(), friends_key, ..new };
            account.id.clone()
        }
        None => {
            let id = new.id.clone();
            data.accounts.push(new);
            id
        }
    };
    if let Some(old) = corrected.map(|i| data.accounts[i].id.clone()).filter(|old| *old != id) {
        data.accounts.retain(|a| a.id != old);
    }
    data.active_account_id = Some(id);
    Ok(())
}

/// The mod deletes the file as soon as it reads it, but an older modpack does not know it
/// and a game that crashes early never gets to read it.
pub fn clear_launch_session(game_dir: &Path) {
    let _ = fs::remove_file(launch_session_path(game_dir));
}

pub fn write_launch_session(game_dir: &Path, account: &Account, reopens: bool) -> Result<(), String> {
    let payload = LaunchSessionPayload {
        auth_mode: match account.kind {
            AccountKind::Microsoft => "microsoft".to_string(),
            AccountKind::CalvosCraft => "offline".to_string(),
        },
        username: account.username.clone(),
        password: account.password.clone().filter(|_| account.kind == AccountKind::CalvosCraft),
        account_action: account.action,
        skin_source: account.skin.source.clone(),
        skin_url: account.skin.url.clone(),
        skin_nick: account.skin.mojang_nick.clone(),
        skin_variant: account.skin.variant.clone(),
        reopens,
    };

    let json = serde_json::to_string(&payload).map_err(|e| e.to_string())?;
    write_atomic(&launch_session_path(game_dir), json.as_bytes(), true)
        .map_err(|e| format!("No se ha podido preparar la conexión con el servidor: {e}"))
}

// --- Microsoft OAuth Device Code Flow -> Xbox Live -> XSTS -> Minecraft Services ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceCodeInfo {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
}

pub enum DevicePoll {
    Pending,
    /// Microsoft wants 5 more seconds between questions
    SlowDown,
    Done(Box<Account>),
}

#[derive(Debug, Deserialize)]
struct MsTokenResponse {
    access_token: Option<String>,
    refresh_token: Option<String>,
    expires_in: Option<i64>,
    error: Option<String>,
    error_description: Option<String>,
}

pub async fn start_microsoft_device_code(
    client: &Client,
) -> Result<DeviceCodeInfo, String> {
    let resp = client
        .post("https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode")
        .form(&[
            ("client_id", MICROSOFT_CLIENT_ID),
            ("scope", "XboxLive.signin offline_access"),
        ])
        .send()
        .await
        .map_err(|e| format!("No se ha podido conectar con Microsoft: {e}"))?;

    if !resp.status().is_success() {
        let text = resp.text().await.unwrap_or_default();
        return Err(format!("Microsoft no ha facilitado el código: {text}"));
    }

    resp.json::<DeviceCodeInfo>()
        .await
        .map_err(|e| format!("La respuesta de Microsoft no es válida: {e}"))
}

pub async fn poll_microsoft_device_code(
    client: &Client,
    device_code: &str,
) -> Result<DevicePoll, String> {
    let resp = match client
        .post("https://login.microsoftonline.com/consumers/oauth2/v2.0/token")
        .form(&[
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ("client_id", MICROSOFT_CLIENT_ID),
            ("device_code", device_code),
        ])
        .send()
        .await
    {
        Ok(resp) => resp,
        Err(_) => return Ok(DevicePoll::SlowDown), // A cut in the connection is not a refusal
    };

    let token: MsTokenResponse = resp
        .json()
        .await
        .map_err(|e| format!("La respuesta de Microsoft no es válida: {e}"))?;

    if let Some(err) = token.error {
        return match err.as_str() {
            "authorization_pending" => Ok(DevicePoll::Pending),
            "slow_down" => Ok(DevicePoll::SlowDown),
            "expired_token" => Err("El código ha caducado. Solicita uno nuevo.".into()),
            "authorization_declined" | "access_denied" => Err("La conexión se ha cancelado en la página de Microsoft.".into()),
            _ => Err(format!(
                "Microsoft no ha aceptado la conexión: {}",
                token.error_description.unwrap_or(err)
            )),
        };
    }

    let ms_access = token
        .access_token
        .ok_or_else(|| "La respuesta de Microsoft no es válida: falta el acceso".to_string())?;
    let account = exchange_ms_token_for_minecraft(
        client,
        &ms_access,
        token.refresh_token,
        token.expires_in.unwrap_or(3600),
    )
    .await?;
    Ok(DevicePoll::Done(Box::new(account)))
}

/// Times a new session is asked for if Minecraft does not accept the one it has just given
const RENEWALS: u32 = 2;

/// Leaves the account with a session that the server is going to accept, renewing it only if needed.
pub async fn ensure_microsoft_session(client: &Client, account: &Account) -> Result<Account, String> {
    settle_session(
        account,
        |a| async move { session::check(client, &a).await },
        |a| async move { renew_microsoft_account(client, &a).await },
    )
    .await
}

async fn settle_session<C, R>(
    account: &Account,
    check: impl Fn(Account) -> C,
    renew: impl Fn(Account) -> R,
) -> Result<Account, String>
where
    C: std::future::Future<Output = Found>,
    R: std::future::Future<Output = Result<Account, String>>,
{
    let mut usable = None; // Accepted, although it does not show its profile
    let in_date = account.expires_at.is_some_and(|exp| exp > Utc::now().timestamp() + 300);
    if in_date && account.access_token.is_some() {
        let found = check(account.clone()).await;
        if found.has_profile && found.answer.refusal().is_none() {
            return Ok(found.with_name(account.clone()));
        }
        if let Some(e) = found.answer.refusal().filter(|r| !r.renewable()) {
            return Err(e.message().into());
        }
        if found.answer == Answer::Accepted {
            usable = Some(found.with_name(account.clone()));
        }
    }

    let mut current = account.clone();
    for attempt in 1.. {
        current = match renew(current).await {
            Ok(renewed) => renewed,
            Err(e) => return usable.ok_or(e),
        };
        let found = check(current.clone()).await;
        let refusal = found.answer.refusal();
        if refusal.is_none() && (found.has_profile || attempt >= RENEWALS) {
            return Ok(current); // Without a visible profile, but accepted: Minecraft is the one that knows
        }
        if let Some(r) = refusal.filter(|r| attempt >= RENEWALS || !r.renewable()) {
            return Err(r.message().into());
        }
        // A profile that has just been created takes a moment to reach the session
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    }
    unreachable!()
}

async fn renew_microsoft_account(client: &Client, account: &Account) -> Result<Account, String> {
    const EXPIRED: &str = "La sesión de Microsoft ha caducado. Conecta la cuenta de nuevo.";
    let refresh = account.refresh_token.as_deref().ok_or(EXPIRED)?;

    let resp = client
        .post("https://login.microsoftonline.com/consumers/oauth2/v2.0/token")
        .form(&[
            ("grant_type", "refresh_token"),
            ("client_id", MICROSOFT_CLIENT_ID),
            ("refresh_token", refresh),
            ("scope", "XboxLive.signin offline_access"),
        ])
        .send()
        .await
        .map_err(|e| format!("No se ha podido renovar la sesión de Microsoft: {e}"))?;

    let token: MsTokenResponse = resp
        .json()
        .await
        .map_err(|e| format!("No se ha podido renovar la sesión de Microsoft: {e}"))?;

    let ms_access = match (token.access_token, token.error.as_deref()) {
        (Some(access), _) => access,
        // A fault on their side is not solved by signing in again
        (None, Some(e @ ("temporarily_unavailable" | "server_error"))) => {
            return Err(format!("Microsoft no está disponible. Inténtalo dentro de unos minutos: {e}"))
        }
        (None, _) => return Err(EXPIRED.into()),
    };

    exchange_ms_token_for_minecraft(
        client,
        &ms_access,
        token.refresh_token.or_else(|| account.refresh_token.clone()),
        token.expires_in.unwrap_or(3600),
    )
    .await
}

const SERVICES_URL: &str = "https://api.minecraftservices.com";

/// The access of the official launcher goes first: with recent accounts, the one of other programs gives a
/// session that does not say which player it belongs to, and no server accepts it.
async fn sign_in_to_minecraft(client: &Client, base: &str, identity: &str) -> Result<(String, i64), String> {
    let official = serde_json::json!({ "xtoken": identity, "platform": "PC_LAUNCHER" });
    if let Ok(session) = ask_minecraft_session(client, format!("{base}/launcher/login"), official).await {
        return Ok(session);
    }
    let other = serde_json::json!({ "identityToken": identity });
    ask_minecraft_session(client, format!("{base}/authentication/login_with_xbox"), other).await
}

async fn ask_minecraft_session(client: &Client, url: String, body: serde_json::Value) -> Result<(String, i64), String> {
    let session: serde_json::Value = client
        .post(url)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("No se ha podido conectar con los servicios de Minecraft: {e}"))?
        .json()
        .await
        .map_err(|e| format!("La respuesta de los servicios de Minecraft no es válida: {e}"))?;
    let token = session["access_token"]
        .as_str()
        .ok_or_else(|| "La respuesta de los servicios de Minecraft no es válida: falta el acceso".to_string())?;
    Ok((token.to_string(), session["expires_in"].as_i64().unwrap_or(86400)))
}

async fn exchange_ms_token_for_minecraft(
    client: &Client,
    ms_access_token: &str,
    refresh_token: Option<String>,
    _ms_expires_in: i64,
) -> Result<Account, String> {
    // 1. Xbox Live Auth
    let xbl_body = serde_json::json!({
        "Properties": {
            "AuthMethod": "RPS",
            "SiteName": "user.auth.xboxlive.com",
            "RpsTicket": format!("d={ms_access_token}")
        },
        "RelyingParty": "http://auth.xboxlive.com",
        "TokenType": "JWT"
    });

    let xbl_resp: serde_json::Value = client
        .post("https://user.auth.xboxlive.com/user/authenticate")
        .json(&xbl_body)
        .send()
        .await
        .map_err(|e| format!("No se ha podido conectar con Xbox Live: {e}"))?
        .json()
        .await
        .map_err(|e| format!("La respuesta de Xbox Live no es válida: {e}"))?;

    let xbl_token = xbl_resp["Token"]
        .as_str()
        .ok_or_else(|| "La respuesta de Xbox Live no es válida: falta el acceso".to_string())?;
    let uhs = xbl_resp["DisplayClaims"]["xui"][0]["uhs"]
        .as_str()
        .ok_or_else(|| "La respuesta de Xbox Live no es válida: falta el identificador".to_string())?;

    // 2. XSTS Token
    let xsts_body = serde_json::json!({
        "Properties": {
            "SandboxId": "RETAIL",
            "UserTokens": [xbl_token]
        },
        "RelyingParty": "rp://api.minecraftservices.com/",
        "TokenType": "JWT"
    });

    let xsts_resp: serde_json::Value = client
        .post("https://xsts.auth.xboxlive.com/xsts/authorize")
        .json(&xsts_body)
        .send()
        .await
        .map_err(|e| format!("No se ha podido conectar con Xbox Live: {e}"))?
        .json()
        .await
        .map_err(|e| format!("La respuesta de Xbox Live no es válida: {e}"))?;

    if let Some(xerr) = xsts_resp["XErr"].as_u64() {
        let msg = match xerr {
            2148916233 => "Esta cuenta de Microsoft no tiene perfil de Xbox. Crea uno en xbox.com.".to_string(),
            2148916235 => "Xbox Live no está disponible en el país de esta cuenta.".to_string(),
            2148916236 | 2148916237 => "Xbox requiere una verificación de edad. Complétala en xbox.com con esta cuenta.".to_string(),
            2148916238 => "Esta cuenta requiere una autorización familiar en Xbox.".to_string(),
            _ => format!("Xbox Live no ha aceptado la cuenta: error {xerr}"),
        };
        return Err(msg);
    }

    let xsts_token = xsts_resp["Token"]
        .as_str()
        .ok_or_else(|| "La respuesta de Xbox Live no es válida: falta la autorización".to_string())?;

    // 3. Minecraft Services Login
    let (mc_access_token, mc_expires_in) =
        sign_in_to_minecraft(client, SERVICES_URL, &format!("XBL3.0 x={uhs};{xsts_token}")).await?;

    // 4. Minecraft Profile (verifies ownership + gets UUID, username, active skin)
    let profile_resp = client
        .get("https://api.minecraftservices.com/minecraft/profile")
        .bearer_auth(&mc_access_token)
        .send()
        .await
        .map_err(|e| format!("No se ha podido consultar el perfil de Minecraft: {e}"))?;

    match profile_resp.status() {
        StatusCode::NOT_FOUND => {
            return Err("Esta cuenta de Microsoft no tiene un perfil de Minecraft Java. Si has comprado el juego, abre una vez el launcher oficial y elige tu nombre de jugador. En caso contrario, crea una cuenta de CalvosCraft.".into())
        }
        status if !status.is_success() => {
            return Err(format!("Los servicios de Minecraft no están disponibles. Inténtalo dentro de unos minutos: {status}"))
        }
        _ => {}
    }

    let profile: serde_json::Value = profile_resp
        .json()
        .await
        .map_err(|e| format!("El perfil de Minecraft no es válido: {e}"))?;

    let raw_id = profile["id"]
        .as_str()
        .ok_or_else(|| "El perfil de Minecraft no es válido: falta el identificador".to_string())?;
    let uuid = if raw_id.len() == 32 {
        format!(
            "{}-{}-{}-{}-{}",
            &raw_id[0..8],
            &raw_id[8..12],
            &raw_id[12..16],
            &raw_id[16..20],
            &raw_id[20..32]
        )
    } else {
        raw_id.to_string()
    };

    let username = profile["name"]
        .as_str()
        .ok_or_else(|| "El perfil de Minecraft no es válido: falta el nombre".to_string())?
        .to_string();

    let mut skin = SkinInfo::default();
    if let Some(skins) = profile["skins"].as_array() {
        if let Some(active) = skins
            .iter()
            .find(|s| s["state"].as_str() == Some("ACTIVE"))
            .or_else(|| skins.first())
        {
            skin.source = "mojang".to_string();
            skin.url = active["url"].as_str().map(|s| s.to_string());
            skin.mojang_nick = Some(username.clone());
            skin.variant = active["variant"]
                .as_str()
                .unwrap_or("CLASSIC")
                .to_lowercase();
        }
    }

    Ok(Account {
        id: Uuid::new_v4().to_string(),
        username,
        uuid,
        kind: AccountKind::Microsoft,
        password: None,
        action: None,
        issue: None,
        access_token: Some(mc_access_token),
        refresh_token,
        expires_at: Some(Utc::now().timestamp() + mc_expires_in),
        friends_key: None,
        skin,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launch_session_is_private_and_can_be_removed() {
        let dir = std::env::temp_dir().join(format!("calvoscraft-{}", Uuid::new_v4()));
        let password = "cla\"ve\\ ñ 1234";
        let account = create_calvos_account("CalvoNuevo".into(), password.into(), AccountAction::Register).unwrap();
        let path = launch_session_path(&dir);

        for _ in 0..2 {
            write_launch_session(&dir, &account, true).unwrap();
        }
        let saved: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved["password"], password);
        assert_eq!(saved["reopens"], true);
        assert_eq!(saved["account_action"], "register");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        }

        clear_launch_session(&dir);
        assert!(!path.exists());
        clear_launch_session(&dir); // Nothing to remove: not an error
        fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn the_session_is_renewed_only_when_it_helps() {
        use std::cell::Cell;
        use crate::session::Refusal;
        use Answer::{Accepted, Refused, Unknown};
        let session = Refused(Refusal::Session);
        let mut account = create_calvos_account("Calvo".into(), "1234".into(), AccountAction::Login).unwrap();
        account.access_token = Some("0".into());
        account.expires_at = Some(Utc::now().timestamp() + 9999);
        // What Minecraft answers to each session, whether Microsoft renews, and the session that is left
        #[rustfmt::skip]
        let cases: [(&[(Answer, bool)], bool, Result<&str, Refusal>); 11] = [
            (&[(Accepted, true)], true, Ok("0")),
            (&[(Unknown, true)], false, Ok("0")),
            (&[(session, true), (Accepted, true)], true, Ok("1")),
            (&[(Accepted, false), (Accepted, true)], true, Ok("1")),
            (&[(Accepted, false)], false, Ok("0")),
            (&[(session, false), (session, false), (Accepted, true)], true, Ok("2")),
            (&[(session, false), (session, false), (session, false)], true, Err(Refusal::Session)),
            (&[(session, true), (session, true), (session, true)], true, Err(Refusal::Session)),
            (&[(session, false), (Accepted, false), (Accepted, false)], true, Ok("2")),
            (&[(session, true), (Unknown, true)], true, Ok("1")),
            (&[(Refused(Refusal::Multiplayer), true)], true, Err(Refusal::Multiplayer)),
        ];
        for (answers, renews, expected) in cases {
            let (asked, renewed) = (Cell::new(0), Cell::new(0));
            let result = settle_session(
                &account,
                |_| {
                    let (answer, has_profile) = answers[asked.replace(asked.get() + 1)];
                    async move { Found { answer, has_profile, name: None } }
                },
                |mut a| {
                    renewed.set(renewed.get() + 1);
                    a.access_token = Some(renewed.get().to_string());
                    async move { if renews { Ok(a) } else { Err("sin conexión".into()) } }
                },
            )
            .await;
            let token = result.map(|a| a.access_token.unwrap());
            assert_eq!(token, expected.map(String::from).map_err(|r| r.message().to_string()), "{answers:?}");
            assert_eq!(asked.get(), answers.len(), "{answers:?}");
        }
    }

    #[tokio::test]
    async fn the_official_access_goes_first() {
        const OFFICIAL: (&str, u16, &str) = ("/launcher/login", 200, r#"{"access_token":"oficial","expires_in":60}"#);
        const OTHER: (&str, u16, &str) = ("/authentication/login_with_xbox", 200, r#"{"access_token":"otro"}"#);
        const REFUSED: (&str, u16, &str) = ("/launcher/login", 401, r#"{"error":"UNAUTHORIZED"}"#);
        const DOWN: (&str, u16, &str) = ("/launcher/login", 503, "<html>");
        let client = Client::builder().no_proxy().build().unwrap();
        for (answers, expected) in [
            (vec![OFFICIAL], ("oficial", 60)),
            (vec![REFUSED, OTHER], ("otro", 86400)),
            (vec![DOWN, OTHER], ("otro", 86400)),
        ] {
            let base = crate::session::answering(answers).await;
            let session = sign_in_to_minecraft(&client, &base, "XBL3.0 x=1;2").await.unwrap();
            assert_eq!(session, (expected.0.to_string(), expected.1));
        }
    }

    fn with(names: &[&str]) -> LauncherData {
        let mut data = LauncherData::default();
        for name in names {
            data.accounts.push(create_calvos_account(name.to_string(), "1234".into(), AccountAction::Login).unwrap());
        }
        data
    }

    #[test]
    fn the_note_to_reopen_counts_once_and_soon() {
        let dir = std::env::temp_dir().join(format!("calvoscraft-{}", Uuid::new_v4()));
        let note = launch_session_path(&dir).with_file_name("reopen");
        assert!(!take_reopen(&dir));
        write_atomic(&note, b"", false).unwrap();
        assert!(take_reopen(&dir) && !take_reopen(&dir));
        write_atomic(&note, b"", false).unwrap();
        let yesterday = std::time::SystemTime::now() - std::time::Duration::from_secs(86_400);
        fs::File::options().write(true).open(&note).unwrap().set_modified(yesterday).unwrap();
        assert!(!take_reopen(&dir) && !note.exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn what_the_server_rejects_is_noted_only_in_that_account() {
        let dir = std::env::temp_dir().join(format!("calvoscraft-{}", Uuid::new_v4()));
        let note = launch_session_path(&dir).with_file_name("launch-result.json");
        let mut data = with(&["CalvoUno", "CalvoDos"]);
        assert!(!note_rejection(&dir, &mut data));
        for (reason, issue, keeps_password) in [
            ("no_account", AccountIssue::NoAccount, true),
            ("name_taken", AccountIssue::NameTaken, false),
            ("wrong_password", AccountIssue::WrongPassword, false),
        ] {
            data.accounts[1].password = Some("1234".into());
            write_atomic(&note, format!(r#"{{"{reason}":"calvodos"}}"#).as_bytes(), false).unwrap();
            assert!(note_rejection(&dir, &mut data));
            assert_eq!((data.accounts[1].issue, data.accounts[1].password.is_some()), (Some(issue), keeps_password));
            assert!(data.accounts[0].issue.is_none() && data.accounts[0].password.is_some());
            assert!(!note.exists() && !note_rejection(&dir, &mut data));
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn correcting_an_account_keeps_its_place_and_its_skin() {
        let mut data = with(&["CalvoUno", "CalbDos"]);
        data.accounts[1].issue = Some(AccountIssue::NoAccount);
        data.accounts[1].skin.variant = "slim".into();
        let old = data.accounts[1].id.clone();
        let new = create_calvos_account("CalvoDos".into(), "5678".into(), AccountAction::Login).unwrap();
        keep_account(&mut data, new, Some(&old)).unwrap();
        assert_eq!((data.accounts.len(), data.active_account_id.as_deref()), (2, Some(old.as_str())));
        let fixed = &data.accounts[1];
        assert_eq!((fixed.username.as_str(), fixed.skin.variant.as_str(), fixed.issue), ("CalvoDos", "slim", None));
        assert_eq!((fixed.password.as_deref(), &fixed.uuid), (Some("5678"), &offline_uuid("CalvoDos")));

        // Corrected with the name of another saved account: only that one is left
        let new = create_calvos_account("CalvoUno".into(), "9999".into(), AccountAction::Login).unwrap();
        keep_account(&mut data, new, Some(&old)).unwrap();
        assert_eq!((data.accounts.len(), data.accounts[0].password.as_deref()), (1, Some("9999")));
        assert_eq!(data.active_account_id.as_deref(), Some(data.accounts[0].id.as_str()));
    }

    #[test]
    fn registering_does_not_touch_an_account_that_is_already_saved() {
        let mut data = with(&["CalvoUno"]);
        let new = |action| create_calvos_account("calvouno".into(), "5678".into(), action).unwrap();
        assert!(keep_account(&mut data, new(AccountAction::Register), None).is_err());
        assert_eq!(data.accounts[0].password.as_deref(), Some("1234"));
        data.accounts[0].issue = Some(AccountIssue::NoAccount); // The server has said that it does not exist
        keep_account(&mut data, new(AccountAction::Register), None).unwrap();
        keep_account(&mut data, new(AccountAction::Login), None).unwrap();
        assert_eq!((data.accounts.len(), data.accounts[0].username.as_str()), (1, "calvouno"));
    }

    #[test]
    fn passwords_are_measured_in_letters() {
        assert!(validate_password("ñañá").is_ok());
        assert!(validate_password(&"ñ".repeat(64)).is_ok());
        assert!(validate_password("ñañ").is_err());
        assert!(validate_password(&"ñ".repeat(65)).is_err());
    }
}
