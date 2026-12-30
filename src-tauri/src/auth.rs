use crate::config::{Account, AccountAction, AccountIssue, AccountKind, LauncherData, SkinInfo, MICROSOFT_CLIENT_ID};
use crate::net::write_atomic;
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
            *account = Account { id: account.id.clone(), skin: account.skin.clone(), ..new };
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

pub fn write_launch_session(game_dir: &Path, account: &Account) -> Result<(), String> {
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

enum CachedToken {
    Valid(Option<String>),
    Invalid,
    Unreachable,
}

/// Checks whether a non-expired Minecraft access token is still accepted by Mojang
/// so revoked or clock-skewed sessions are refreshed before launching.
async fn verify_cached_token(client: &Client, access_token: &str) -> CachedToken {
    let resp = client
        .get("https://api.minecraftservices.com/minecraft/profile")
        .bearer_auth(access_token)
        .timeout(std::time::Duration::from_secs(5))
        .send()
        .await;
    match resp {
        Ok(r) if r.status().is_success() => {
            let name = r
                .json::<serde_json::Value>()
                .await
                .ok()
                .and_then(|p| p["name"].as_str().map(String::from));
            CachedToken::Valid(name)
        }
        Ok(r) if matches!(r.status(), StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) => {
            CachedToken::Invalid
        }
        _ => CachedToken::Unreachable,
    }
}

pub async fn refresh_microsoft_account(
    client: &Client,
    account: &Account,
) -> Result<Account, String> {
    let now = Utc::now().timestamp();
    if let (Some(tok), Some(exp)) = (&account.access_token, account.expires_at) {
        if exp > now + 300 {
            match verify_cached_token(client, tok).await {
                CachedToken::Valid(fresh_name) => {
                    let mut out = account.clone();
                    if let Some(name) = fresh_name {
                        out.username = name;
                    }
                    return Ok(out);
                }
                CachedToken::Unreachable => return Ok(account.clone()),
                CachedToken::Invalid => {} // Fall through and renew via refresh_token
            }
        }
    }

    let refresh = account
        .refresh_token
        .as_deref()
        .ok_or_else(|| "La sesión de Microsoft ha caducado. Conecta la cuenta de nuevo.".to_string())?;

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

    let ms_access = token
        .access_token
        .ok_or_else(|| "La sesión de Microsoft ha caducado. Conecta la cuenta de nuevo.".to_string())?;

    exchange_ms_token_for_minecraft(
        client,
        &ms_access,
        token.refresh_token.or_else(|| account.refresh_token.clone()),
        token.expires_in.unwrap_or(3600),
    )
    .await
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
    let mc_body = serde_json::json!({
        "identityToken": format!("XBL3.0 x={uhs};{xsts_token}")
    });

    let mc_resp: serde_json::Value = client
        .post("https://api.minecraftservices.com/authentication/login_with_xbox")
        .json(&mc_body)
        .send()
        .await
        .map_err(|e| format!("No se ha podido conectar con los servicios de Minecraft: {e}"))?
        .json()
        .await
        .map_err(|e| format!("La respuesta de los servicios de Minecraft no es válida: {e}"))?;

    let mc_access_token = mc_resp["access_token"]
        .as_str()
        .ok_or_else(|| "La respuesta de los servicios de Minecraft no es válida: falta el acceso".to_string())?
        .to_string();
    let mc_expires_in = mc_resp["expires_in"].as_i64().unwrap_or(86400);

    // 4. Minecraft Profile (verifies ownership + gets UUID, username, active skin)
    let profile_resp = client
        .get("https://api.minecraftservices.com/minecraft/profile")
        .bearer_auth(&mc_access_token)
        .send()
        .await
        .map_err(|e| format!("No se ha podido consultar el perfil de Minecraft: {e}"))?;

    match profile_resp.status() {
        StatusCode::NOT_FOUND => {
            return Err("Esta cuenta de Microsoft no tiene Minecraft Java. Crea una cuenta de CalvosCraft para jugar.".into())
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
            write_launch_session(&dir, &account).unwrap();
        }
        let saved: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved["password"], password);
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

    fn with(names: &[&str]) -> LauncherData {
        let mut data = LauncherData::default();
        for name in names {
            data.accounts.push(create_calvos_account(name.to_string(), "1234".into(), AccountAction::Login).unwrap());
        }
        data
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
