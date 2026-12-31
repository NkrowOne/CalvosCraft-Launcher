//! The friends of an account. The list is in the server, the same one that is seen in the game: here it is read and changed
//! without entering, through the port of the game. The question goes signed in the address of a status request, and whoever
//! does not understand it answers as always. The format is explained in RELEVO.md, in the repository of the server.

use crate::config::Account;
use crate::server_ping::{self, is_player_name};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::Path;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;
use tokio::time::timeout;

const LIMIT: Duration = Duration::from_secs(5);
const MAX_MESSAGE: usize = 200;

/// What the clock of the server is ahead of this one, in milliseconds. Only known if it has been needed.
static AHEAD: AtomicI64 = AtomicI64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Bond {
    Friend,
    /// It waits for the answer of this player
    Received,
    /// It waits for the answer of the other one
    Sent,
    None,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub bond: Bond,
    pub online: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    /// The server does not have this yet: the list is the one saved in this computer
    Old,
    /// The account has not entered since the server has it
    NoKey,
    Ready,
    /// The list cannot be seen now. `message` says why, if there has been an answer
    Away,
}

#[derive(Debug, Clone, Serialize)]
pub struct Social {
    /// Whose list it is: the active account can change while the server answers
    pub account_id: Option<String>,
    pub standing: Standing,
    pub people: Vec<Person>,
    pub found: Vec<Person>,
    /// What the server says about the change, or why the list cannot be seen
    pub message: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    View,
    Search,
    Request,
    Accept,
    Reject,
    Cancel,
    Remove,
}

impl Action {
    fn word(self) -> &'static str {
        match self {
            Action::View => "ver",
            Action::Search => "buscar",
            Action::Request => "pedir",
            Action::Accept => "aceptar",
            Action::Reject => "rechazar",
            Action::Cancel => "cancelar",
            Action::Remove => "quitar",
        }
    }

    /// What is sent is part of an address with bars: only names and identifiers.
    fn accepts(self, who: &str) -> bool {
        match self {
            Action::View => who == "-",
            Action::Search => is_player_name(who) && who.len() >= 3,
            Action::Request => is_id(who) || is_player_name(who),
            _ => is_id(who),
        }
    }
}

fn is_id(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// What the game leaves for the launcher (see `take_key`), and what is kept with the account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FriendsKey {
    account: String,
    key: [u8; 32],
}

impl FriendsKey {
    fn new(account: &str, key: &str) -> Option<Self> {
        let account = account.replace('-', "").to_lowercase();
        let mut bytes = [0; 32];
        hex::decode_to_slice(key, &mut bytes).ok()?;
        is_id(&account).then_some(Self { account, key: bytes })
    }

    fn read(saved: &str) -> Option<Self> {
        let (account, key) = saved.split_once(':')?;
        Self::new(account, key)
    }

    fn write(&self) -> String {
        format!("{}:{}", self.account, hex::encode(self.key))
    }

    fn sign(&self, text: &str) -> String {
        let pad = |with: u8| {
            let mut block = [with; 64];
            block.iter_mut().zip(self.key).for_each(|(b, k)| *b ^= k);
            block
        };
        let inner = Sha256::new().chain_update(pad(0x36)).chain_update(text).finalize();
        hex::encode(Sha256::new().chain_update(pad(0x5c)).chain_update(inner).finalize())
    }

    fn question(&self, now: i64, action: Action, who: &str) -> String {
        let text = format!("calvoscraft-amigos/1/{}/{now}/{}/{who}", self.account, action.word());
        format!("{text}/{}", self.sign(&text))
    }
}

#[derive(Deserialize)]
struct KeyFile {
    account: String,
    name: String,
    key: String,
}

/// Our mod leaves the key in this file on entering the server. It goes to its account, encrypted, and the file is deleted.
/// Returns whether some account has changed.
pub fn take_key(game_dir: &Path, accounts: &mut [Account]) -> bool {
    let file = game_dir.join(".calvoscraft-launcher/friends-key.json");
    let Ok(text) = std::fs::read_to_string(&file) else { return false };
    let _ = std::fs::remove_file(&file);
    let Ok(found) = serde_json::from_str::<KeyFile>(&text) else { return false };
    let Some(key) = FriendsKey::new(&found.account, &found.key) else { return false };
    let same_id = accounts.iter().position(|a| a.uuid.replace('-', "").eq_ignore_ascii_case(&key.account));
    let Some(i) = same_id.or_else(|| accounts.iter().position(|a| a.username == found.name)) else { return false };
    let saved = Some(key.write());
    let new = accounts[i].friends_key != saved;
    accounts[i].friends_key = saved;
    new
}

#[derive(Debug, PartialEq, Eq)]
enum Refusal {
    Old,
    Key,
    Clock(i64),
    /// Whatever the server says about it
    Other(String),
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Answer {
    people: Vec<Person>,
    found: Vec<Person>,
    message: Option<String>,
}

fn person(v: &Value) -> Option<Person> {
    let id = v.get(0)?.as_str().filter(|id| is_id(id))?;
    let name = v.get(1)?.as_str().filter(|n| is_player_name(n))?;
    let bond = match v.get(2)?.as_str()? {
        "amigo" => Bond::Friend,
        "recibida" => Bond::Received,
        "enviada" => Bond::Sent,
        _ => Bond::None,
    };
    Some(Person { id: id.into(), name: name.into(), bond, online: v.get(3)?.as_u64()? == 1 })
}

/// The description of the status, which is another document when the server has understood the question.
fn read_answer(description: &str, now: i64) -> Result<Answer, Refusal> {
    let v: Value = serde_json::from_str(description).map_err(|_| Refusal::Old)?;
    if v["v"].as_u64() != Some(1) {
        return Err(Refusal::Old);
    }
    let people = |list: &Value| list.as_array().map(|l| l.iter().filter_map(person).collect()).unwrap_or_default();
    let message: String = v["mensaje"].as_str().unwrap_or_default().chars().filter(|c| !c.is_control()).take(MAX_MESSAGE).collect();
    if v["ok"].as_bool() == Some(true) {
        return Ok(Answer { people: people(&v["lista"]), found: people(&v["hallados"]), message: Some(message).filter(|m| !m.is_empty()) });
    }
    Err(match v["error"].as_str() {
        Some("llave") => Refusal::Key,
        Some("hora") => Refusal::Clock(v["ahora"].as_i64().unwrap_or(now) - now),
        Some("espera") => Refusal::Other("Has hecho muchos cambios seguidos. Espera 10 segundos y vuelve a intentarlo.".into()),
        _ if message.is_empty() => Refusal::Other("El servidor no ha podido hacerlo. Inténtalo más tarde.".into()),
        _ => Refusal::Other(message),
    })
}

fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

async fn send(host: &str, port: u16, question: &str) -> Option<String> {
    let status = timeout(LIMIT, server_ping::ask(host, port, question)).await.ok()?.ok()?;
    Some(server_ping::extract_motd(status.json.get("description")?))
}

/// The error is what the player reads: only a change can fail. `key` is emptied if the server no longer accepts it.
pub async fn ask(host: &str, port: u16, account_id: Option<String>, key: &mut Option<String>, action: Action, who: &str) -> Result<Social, String> {
    let who = if action == Action::View { "-" } else { who.trim() };
    if !action.accepts(who) {
        return Err("Escribe el nombre completo del jugador: letras sin tilde, números y guiones bajos.".into());
    }
    let without = |standing| Social { account_id: account_id.clone(), standing, people: vec![], found: vec![], message: None };
    let Some(own) = key.as_deref().and_then(FriendsKey::read) else {
        // Nobody signs this one. The answer only serves to know whether the server has the list
        let nobody = FriendsKey { account: "0".repeat(32), key: [0; 32] };
        return Ok(match send(host, port, &nobody.question(now(), Action::View, "-")).await {
            None => without(Standing::Away),
            Some(text) => without(if read_answer(&text, 0) == Err(Refusal::Old) { Standing::Old } else { Standing::NoKey }),
        });
    };
    let refused = |why: &str| if action == Action::View { Ok(Social { message: Some(why.into()), ..without(Standing::Away) }) } else { Err(why.to_string()) };
    for again in [true, false] {
        let time = now() + AHEAD.load(Ordering::Relaxed);
        let Some(text) = send(host, port, &own.question(time, action, who)).await else {
            return if action == Action::View { Ok(without(Standing::Away)) } else { Err("El servidor no responde. Inténtalo dentro de un momento.".into()) };
        };
        match read_answer(&text, now()) {
            Ok(a) => return Ok(Social { people: a.people, found: a.found, message: a.message, ..without(Standing::Ready) }),
            Err(Refusal::Old) => return Ok(without(Standing::Old)),
            Err(Refusal::Key) => {
                *key = None;
                return Ok(without(Standing::NoKey));
            }
            Err(Refusal::Clock(ahead)) if again => AHEAD.store(ahead, Ordering::Relaxed),
            Err(Refusal::Clock(_)) => break,
            Err(Refusal::Other(why)) => return refused(&why),
        }
    }
    refused("La hora de este ordenador no es correcta. Ajústala y vuelve a intentarlo.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{AccountKind, SkinInfo};
    use std::sync::{Arc, Mutex};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    const ID: &str = "7f1c0000000040008000000000000001";
    const OTHER: &str = "7f1c0000000040008000000000000002";

    fn account(name: &str, uuid: &str) -> Account {
        Account {
            id: name.into(),
            username: name.into(),
            uuid: uuid.into(),
            kind: AccountKind::CalvosCraft,
            password: None,
            action: None,
            issue: None,
            access_token: None,
            refresh_token: None,
            expires_at: None,
            friends_key: None,
            skin: SkinInfo::default(),
        }
    }

    /// Each answer, in order, and the questions that arrived. It speaks as the game does.
    async fn server(answers: Vec<String>) -> (u16, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let asked = Arc::new(Mutex::new(vec![]));
        let seen = asked.clone();
        tokio::spawn(async move {
            for description in answers {
                let (mut s, _) = listener.accept().await.unwrap();
                let mut buf = vec![0; 600];
                let mut n = 0;
                while !buf[..n].ends_with(&[1, 1, 0]) {
                    n += s.read(&mut buf[n..]).await.unwrap();
                }
                let text = String::from_utf8_lossy(&buf[..n]).to_string();
                seen.lock().unwrap().push(text[text.find("calvoscraft-amigos").unwrap()..].to_string());
                let json = serde_json::json!({"version": {"name": "26.3"}, "players": {"online": 1, "max": 30}, "description": {"text": description}}).to_string();
                let varint = |mut n: usize| {
                    let mut b = vec![];
                    while n > 127 {
                        b.push(n as u8 | 128);
                        n >>= 7;
                    }
                    b.push(n as u8);
                    b
                };
                let body = [vec![0], varint(json.len()), json.into_bytes()].concat();
                s.write_all(&[varint(body.len()), body].concat()).await.unwrap();
            }
        });
        (port, asked)
    }

    fn key() -> Option<String> {
        Some(format!("{ID}:{}", "0b".repeat(32)))
    }

    #[test]
    fn the_signature_is_the_standard_one() {
        // Checked with: python3 -c "import hmac;print(hmac.new(bytes([11]*32),b'Hi There','sha256').hexdigest())"
        let k = FriendsKey::read(&key().unwrap()).unwrap();
        assert_eq!(k.sign("Hi There"), "198a607eb44bfbc69903a0f1cf2bbdc5ba0aa3f3d9ae3c1c7a3b1696a0b68cf7");
        let q = k.question(1798737000000, Action::Request, "abcdefghijklmnop");
        assert!(q.starts_with(&format!("calvoscraft-amigos/1/{ID}/1798737000000/pedir/abcdefghijklmnop/")));
        assert!(q.len() <= 255, "the game does not read longer addresses");
    }

    #[test]
    fn only_names_and_identifiers_are_sent() {
        assert!(Action::Request.accepts("Marta_99") && Action::Request.accepts(ID) && Action::Search.accepts("mar") && Action::Search.accepts(".movil"));
        for (action, who) in [(Action::Request, "a/b"), (Action::Request, ""), (Action::Search, "ma"), (Action::Accept, "Marta_99"), (Action::Remove, "-")] {
            assert!(!action.accepts(who), "{action:?} {who}");
        }
    }

    #[test]
    fn the_key_goes_to_its_account_and_the_file_disappears() {
        let dir = std::env::temp_dir().join(format!("amigos-{}", std::process::id()));
        std::fs::create_dir_all(dir.join(".calvoscraft-launcher")).unwrap();
        let file = dir.join(".calvoscraft-launcher/friends-key.json");
        let leave = |account: &str, name: &str, key: &str| std::fs::write(&file, serde_json::json!({"account": account, "name": name, "key": key}).to_string()).unwrap();
        let mut accounts = [account("Marta_99", "11111111-1111-3111-8111-111111111111"), account("Nkrow", "7f1c0000-0000-4000-8000-000000000001")];
        let good = "0b".repeat(32);

        leave("7F1C0000-0000-4000-8000-000000000001", "OtroNombre", &good);
        assert!(take_key(&dir, &mut accounts) && !file.exists());
        assert_eq!((accounts[0].friends_key.clone(), accounts[1].friends_key.clone()), (None, key()));
        leave("7f1c0000-0000-4000-8000-000000000001", "Nkrow", &good);
        assert!(!take_key(&dir, &mut accounts), "it was already there");
        leave("7f1c0000-0000-4000-8000-000000000002", "Marta_99", &good);
        assert!(take_key(&dir, &mut accounts) && accounts[0].friends_key.is_some());

        for bad in ["", "zz", "0b0b"] {
            leave("7f1c0000-0000-4000-8000-000000000001", "Nkrow", bad);
            assert!(!take_key(&dir, &mut accounts) && !file.exists());
        }
        assert!(!take_key(&dir, &mut accounts));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn the_list_and_a_change() {
        let answer = serde_json::json!({"v": 1, "ahora": 5, "ok": true, "mensaje": "Solicitud enviada a Marta_99.",
            "lista": [[ID, "Marta_99", "enviada", 0], [OTHER, ".Movil_1", "amigo", 1, "algo nuevo"], ["x", "Malo", "amigo", 1], [ID, "§aMalo", "amigo", 1]]});
        let (port, asked) = server(vec![answer.to_string()]).await;
        let mut k = key();
        let s = ask("127.0.0.1", port, Some("a".into()), &mut k, Action::Request, " Marta_99 ").await.unwrap();
        assert_eq!((s.standing, s.message.as_deref()), (Standing::Ready, Some("Solicitud enviada a Marta_99.")));
        assert_eq!(s.people, [
            Person { id: ID.into(), name: "Marta_99".into(), bond: Bond::Sent, online: false },
            Person { id: OTHER.into(), name: ".Movil_1".into(), bond: Bond::Friend, online: true },
        ]);
        assert!(asked.lock().unwrap()[0].contains("/pedir/Marta_99/"));
        assert!(ask("127.0.0.1", port, Some("a".into()), &mut k, Action::View, "").await.is_ok_and(|s| s.standing == Standing::Away));
        assert!(ask("127.0.0.1", port, Some("a".into()), &mut k, Action::Accept, ID).await.is_err());
    }

    #[tokio::test]
    async fn a_server_without_the_list_and_an_account_without_a_key() {
        let refused = serde_json::json!({"v": 1, "ahora": 5, "ok": false, "mensaje": "", "error": "llave", "lista": []}).to_string();
        let (port, _) = server(vec!["CalvosCraft".into(), "CalvosCraft".into(), refused.clone(), refused]).await;
        let (mut none, mut some) = (None, key());
        assert_eq!(ask("127.0.0.1", port, Some("a".into()), &mut none, Action::View, "").await.unwrap().standing, Standing::Old);
        assert_eq!(ask("127.0.0.1", port, Some("a".into()), &mut some, Action::View, "").await.unwrap().standing, Standing::Old);
        assert!(some.is_some(), "an old server says nothing about the key");
        assert_eq!(ask("127.0.0.1", port, Some("a".into()), &mut none, Action::View, "").await.unwrap().standing, Standing::NoKey);
        assert_eq!(ask("127.0.0.1", port, Some("a".into()), &mut some, Action::View, "").await.unwrap().standing, Standing::NoKey);
        assert_eq!(some, None);
    }

    #[tokio::test]
    async fn a_wrong_clock_is_corrected_once() {
        let late = now() + 3_600_000;
        let wrong = serde_json::json!({"v": 1, "ahora": late, "ok": false, "mensaje": "", "error": "hora"}).to_string();
        let good = serde_json::json!({"v": 1, "ahora": late, "ok": true, "mensaje": "", "lista": []}).to_string();
        let (port, asked) = server(vec![wrong.clone(), good, wrong.clone(), wrong]).await;
        let mut k = key();
        assert_eq!(ask("127.0.0.1", port, Some("a".into()), &mut k, Action::View, "").await.unwrap().standing, Standing::Ready);
        let time: i64 = asked.lock().unwrap()[1].split('/').nth(3).unwrap().parse().unwrap();
        assert!((time - late).abs() < 10_000);
        let s = ask("127.0.0.1", port, Some("a".into()), &mut k, Action::View, "").await.unwrap();
        assert!(s.standing == Standing::Away && s.message.unwrap().contains("hora"));
        AHEAD.store(0, Ordering::Relaxed);
    }
}
