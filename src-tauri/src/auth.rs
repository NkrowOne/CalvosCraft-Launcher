use crate::config::{Account, AccountKind, SkinInfo, MICROSOFT_CLIENT_ID};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use chrono::Utc;
use md5::{Digest, Md5};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use uuid::Uuid;

const SECRET_KEY: &[u8] = b"CalvosCraft-Launcher-LocalVault-v1-gg.calvos";

pub fn encode_secret(plain: &str) -> String {
    let bytes = plain.as_bytes();
    let xored: Vec<u8> = bytes
        .iter()
        .enumerate()
        .map(|(i, b)| b ^ SECRET_KEY[i % SECRET_KEY.len()])
        .collect();
    B64.encode(xored)
}

pub fn decode_secret(enc: &str) -> Option<String> {
    let raw = B64.decode(enc).ok()?;
    let plain: Vec<u8> = raw
        .iter()
        .enumerate()
        .map(|(i, b)| b ^ SECRET_KEY[i % SECRET_KEY.len()])
        .collect();
    String::from_utf8(plain).ok()
}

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

pub fn create_calvos_account(username: String, password: Option<String>) -> Result<Account, String> {
    validate_username(&username)?;
    if let Some(ref p) = password {
        if !p.is_empty() && (p.len() < 4 || p.len() > 64) {
            return Err("La contraseña debe tener entre 4 y 64 caracteres.".into());
        }
    }
    let password_enc = password
        .filter(|p| !p.is_empty())
        .map(|p| encode_secret(&p));
    Ok(Account {
        id: Uuid::new_v4().to_string(),
        uuid: offline_uuid(&username),
        username,
        kind: AccountKind::CalvosCraft,
        password_enc,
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
    skin_source: String,
    skin_url: Option<String>,
    skin_nick: Option<String>,
    skin_variant: String,
}

fn launch_session_path(game_dir: &Path) -> PathBuf {
    game_dir.join(".calvoscraft-launcher").join("launch-session.json")
}

/// The mod deletes the file as soon as it reads it, but an older modpack does not know it
/// and a game that crashes early never gets to read it.
pub fn clear_launch_session(game_dir: &Path) {
    let _ = fs::remove_file(launch_session_path(game_dir));
}

pub fn write_launch_session(game_dir: &Path, account: &Account) -> Result<(), String> {
    clear_launch_session(game_dir); // `mode` below only applies to new files
    let path = launch_session_path(game_dir);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }

    let password = match account.kind {
        AccountKind::CalvosCraft => account
            .password_enc
            .as_deref()
            .and_then(decode_secret),
        AccountKind::Microsoft => None,
    };

    let payload = LaunchSessionPayload {
        auth_mode: match account.kind {
            AccountKind::Microsoft => "microsoft".to_string(),
            AccountKind::CalvosCraft => "offline".to_string(),
        },
        username: account.username.clone(),
        password,
        skin_source: account.skin.source.clone(),
        skin_url: account.skin.url.clone(),
        skin_nick: account.skin.mojang_nick.clone(),
        skin_variant: account.skin.variant.clone(),
    };

    let json = serde_json::to_string(&payload).map_err(|e| e.to_string())?;
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options
        .open(&path)
        .and_then(|mut file| file.write_all(json.as_bytes()))
        .map_err(|e| format!("Error creando sesión de arranque: {e}"))
}

// --- Microsoft OAuth Device Code Flow -> Xbox Live -> XSTS -> Minecraft Services ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceCodeInfo {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
    pub message: Option<String>,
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
        .map_err(|e| format!("Error conectando con Microsoft: {e}"))?;

    if !resp.status().is_success() {
        let text = resp.text().await.unwrap_or_default();
        return Err(format!("Microsoft rechazó la petición de código: {text}"));
    }

    resp.json::<DeviceCodeInfo>()
        .await
        .map_err(|e| format!("Respuesta inválida de Microsoft: {e}"))
}

pub async fn poll_microsoft_device_code(
    client: &Client,
    device_code: &str,
) -> Result<Option<Account>, String> {
    let resp = client
        .post("https://login.microsoftonline.com/consumers/oauth2/v2.0/token")
        .form(&[
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ("client_id", MICROSOFT_CLIENT_ID),
            ("device_code", device_code),
        ])
        .send()
        .await
        .map_err(|e| format!("Error consultando token de Microsoft: {e}"))?;

    let token: MsTokenResponse = resp
        .json()
        .await
        .map_err(|e| format!("Error leyendo respuesta de Microsoft: {e}"))?;

    if let Some(err) = token.error {
        if err == "authorization_pending" || err == "slow_down" {
            return Ok(None);
        }
        return Err(token
            .error_description
            .unwrap_or_else(|| format!("Error de Microsoft: {err}")));
    }

    let ms_access = token
        .access_token
        .ok_or_else(|| "Microsoft no devolvió access_token".to_string())?;
    let account = exchange_ms_token_for_minecraft(
        client,
        &ms_access,
        token.refresh_token,
        token.expires_in.unwrap_or(3600),
    )
    .await?;
    Ok(Some(account))
}

pub async fn refresh_microsoft_account(
    client: &Client,
    account: &Account,
) -> Result<Account, String> {
    let now = Utc::now().timestamp();
    if let (Some(_tok), Some(exp)) = (&account.access_token, account.expires_at) {
        if exp > now + 300 {
            return Ok(account.clone());
        }
    }

    let refresh = account
        .refresh_token
        .as_deref()
        .ok_or_else(|| "Tu sesión de Microsoft ha caducado. Inicia sesión de nuevo.".to_string())?;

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
        .map_err(|e| format!("Error renovando sesión de Microsoft: {e}"))?;

    let token: MsTokenResponse = resp
        .json()
        .await
        .map_err(|e| format!("Respuesta inválida al renovar sesión: {e}"))?;

    let ms_access = token
        .access_token
        .ok_or_else(|| "No se pudo renovar el token de Microsoft. Inicia sesión otra vez.".to_string())?;

    let mut refreshed = exchange_ms_token_for_minecraft(
        client,
        &ms_access,
        token.refresh_token.or_else(|| account.refresh_token.clone()),
        token.expires_in.unwrap_or(3600),
    )
    .await?;
    refreshed.id = account.id.clone();
    Ok(refreshed)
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
        .map_err(|e| format!("Error en Xbox Live: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Error leyendo respuesta de Xbox Live: {e}"))?;

    let xbl_token = xbl_resp["Token"]
        .as_str()
        .ok_or_else(|| "No se obtuvo token de Xbox Live".to_string())?;
    let uhs = xbl_resp["DisplayClaims"]["xui"][0]["uhs"]
        .as_str()
        .ok_or_else(|| "No se obtuvo UHS de Xbox Live".to_string())?;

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
        .map_err(|e| format!("Error en XSTS: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Error leyendo respuesta XSTS: {e}"))?;

    if let Some(xerr) = xsts_resp["XErr"].as_u64() {
        let msg = match xerr {
            2148916233 => "Esta cuenta de Microsoft no tiene perfil de Xbox. Crea uno en xbox.com.",
            2148916238 => "La cuenta es de menor de edad y necesita permiso familiar en Xbox.",
            _ => "Xbox Live rechazó la autorización de la cuenta.",
        };
        return Err(msg.to_string());
    }

    let xsts_token = xsts_resp["Token"]
        .as_str()
        .ok_or_else(|| "No se obtuvo token XSTS".to_string())?;

    // 3. Minecraft Services Login
    let mc_body = serde_json::json!({
        "identityToken": format!("XBL3.0 x={uhs};{xsts_token}")
    });

    let mc_resp: serde_json::Value = client
        .post("https://api.minecraftservices.com/authentication/login_with_xbox")
        .json(&mc_body)
        .send()
        .await
        .map_err(|e| format!("Error iniciando sesión en Minecraft Services: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Error leyendo respuesta de Minecraft Services: {e}"))?;

    let mc_access_token = mc_resp["access_token"]
        .as_str()
        .ok_or_else(|| "No se obtuvo token de Minecraft".to_string())?
        .to_string();
    let mc_expires_in = mc_resp["expires_in"].as_i64().unwrap_or(86400);

    // 4. Minecraft Profile (verifies ownership + gets UUID, username, active skin)
    let profile_resp = client
        .get("https://api.minecraftservices.com/minecraft/profile")
        .bearer_auth(&mc_access_token)
        .send()
        .await
        .map_err(|e| format!("Error consultando perfil de Minecraft: {e}"))?;

    if !profile_resp.status().is_success() {
        return Err(
            "Esta cuenta de Microsoft no tiene Minecraft Java comprado. Puedes entrar con una Cuenta CalvosCraft sin Microsoft."
                .into(),
        );
    }

    let profile: serde_json::Value = profile_resp
        .json()
        .await
        .map_err(|e| format!("Error leyendo perfil de Minecraft: {e}"))?;

    let raw_id = profile["id"]
        .as_str()
        .ok_or_else(|| "Perfil sin UUID".to_string())?;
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
        .ok_or_else(|| "Perfil sin nombre".to_string())?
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
        password_enc: None,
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
        let account = create_calvos_account("CalvoNuevo".into(), Some(password.into())).unwrap();
        let path = launch_session_path(&dir);

        for _ in 0..2 {
            write_launch_session(&dir, &account).unwrap();
        }
        let saved: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved["password"], password);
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
}
