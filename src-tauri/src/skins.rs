use crate::config::{skins_dir, SkinInfo};
use crate::net::{get_json, write_atomic};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use reqwest::multipart::{Form, Part};
use reqwest::Client;
use serde_json::Value;
use std::fs;
use std::path::Path;
use std::time::Duration;

/// Validates that bytes are a PNG with 64x64 or 64x32 dimensions (standard Minecraft skin).
pub fn validate_skin_png(bytes: &[u8]) -> Result<(), String> {
    if bytes.len() < 24 || &bytes[0..8] != b"\x89PNG\r\n\x1a\n" {
        return Err("El archivo no es una imagen PNG.".into());
    }
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    if width != 64 || (height != 64 && height != 32) {
        return Err(format!(
            "La skin debe medir 64×64 o 64×32 píxeles. El archivo mide {width}×{height}."
        ));
    }
    Ok(())
}

/// MineSkin signs the image as a real Minecraft texture. Without a key it takes one every few seconds,
/// and it says how long to wait: a key inside the launcher would be public.
async fn sign_skin(client: &Client, png: &[u8], variant: &str) -> Result<String, String> {
    for _ in 0..4 {
        let part = Part::bytes(png.to_vec())
            .file_name("skin.png")
            .mime_str("image/png")
            .map_err(|e| e.to_string())?;
        let form = Form::new()
            .text("variant", variant.to_string())
            .text("visibility", "unlisted")
            .part("file", part);
        let body: Value = client
            .post("https://api.mineskin.org/v2/generate")
            .timeout(Duration::from_secs(90)) // It answers when the skin is ready
            .multipart(form)
            .send()
            .await
            .map_err(|e| format!("No se ha podido subir la skin a MineSkin: {e}"))?
            .json()
            .await
            .map_err(|e| format!("La respuesta de MineSkin no es válida: {e}"))?;
        if let Some(url) = body.pointer("/skin/texture/url/skin").and_then(Value::as_str) {
            return Ok(url.to_string());
        }
        let error = &body["errors"][0];
        if error["code"] != "rate_limit" {
            return Err(format!(
                "MineSkin no ha aceptado la skin: {}",
                error["message"].as_str().unwrap_or("motivo no indicado")
            ));
        }
        let wait = body.pointer("/rateLimit/next/relative").and_then(Value::as_u64).unwrap_or(6000);
        if wait > 30_000 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(wait + 250)).await;
    }
    Err("Se han subido demasiadas skins seguidas. Inténtalo dentro de unos minutos.".into())
}

/// Uploads a local PNG skin file to MineSkin so it gets a real signed Mojang texture URL.
/// SkinRestorer on CalvosCraft then applies that URL so EVERYONE (Java + Bedrock) sees the skin.
pub async fn upload_custom_skin(
    client: &Client,
    account_id: &str,
    file_path: &str,
    variant: &str,
) -> Result<SkinInfo, String> {
    let bytes = fs::read(Path::new(file_path))
        .map_err(|e| format!("No se ha podido leer el archivo: {e}"))?;
    validate_skin_png(&bytes)?;

    let local_dest = skins_dir().join(format!("{account_id}.png"));
    write_atomic(&local_dest, &bytes, false)
        .map_err(|e| format!("No se ha podido guardar la skin: {e}"))?;

    let normalized_variant = if variant == "slim" { "slim" } else { "classic" };

    let texture_url = sign_skin(client, &bytes, normalized_variant).await.inspect_err(|_| {
        let _ = fs::remove_file(&local_dest);
    })?;

    Ok(SkinInfo {
        source: "custom".to_string(),
        url: Some(texture_url),
        mojang_nick: None,
        local_file: Some(local_dest.to_string_lossy().to_string()),
        variant: normalized_variant.to_string(),
    })
}

/// Fetches a skin from an existing Minecraft Java player username via Mojang API.
pub async fn fetch_mojang_skin(client: &Client, username: &str) -> Result<SkinInfo, String> {
    let clean = username.trim();
    if clean.len() < 3 || clean.len() > 16 {
        return Err("El nombre debe tener entre 3 y 16 letras o números.".into());
    }

    let profile_url = format!(
        "https://api.mojang.com/users/profiles/minecraft/{}",
        urlencoding::encode(clean)
    );
    let resp = client
        .get(&profile_url)
        .send()
        .await
        .map_err(|e| format!("No se ha podido conectar con Mojang: {e}"))?;
    if matches!(resp.status().as_u16(), 204 | 404) {
        return Err(format!("No existe ningún jugador oficial llamado «{clean}»."));
    }
    let basic: Value = resp
        .error_for_status()
        .map_err(|e| format!("Mojang no está disponible. Inténtalo dentro de unos minutos: {e}"))?
        .json()
        .await
        .map_err(|e| e.to_string())?;
    let id = basic["id"]
        .as_str()
        .ok_or_else(|| "La respuesta de Mojang no es válida: falta el identificador".to_string())?;

    let session_url = format!("https://sessionserver.mojang.com/session/minecraft/profile/{id}");
    let session: Value = get_json(client, &session_url, "la skin de ese jugador").await?;

    let props = session["properties"]
        .as_array()
        .ok_or_else(|| "Este jugador usa la skin predeterminada.".to_string())?;
    let tex_b64 = props
        .iter()
        .find(|p| p["name"].as_str() == Some("textures"))
        .and_then(|p| p["value"].as_str())
        .ok_or_else(|| "Este jugador usa la skin predeterminada.".to_string())?;

    let decoded = B64
        .decode(tex_b64)
        .map_err(|e| format!("La skin de este jugador no es válida: {e}"))?;
    let tex_json: Value =
        serde_json::from_slice(&decoded).map_err(|e| e.to_string())?;

    let url = tex_json
        .pointer("/textures/SKIN/url")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| "Este jugador usa la skin predeterminada.".to_string())?;

    let variant = tex_json
        .pointer("/textures/SKIN/metadata/model")
        .and_then(|v| v.as_str())
        .map(|m| if m == "slim" { "slim" } else { "classic" })
        .unwrap_or("classic")
        .to_string();

    Ok(SkinInfo {
        source: "mojang".to_string(),
        url: Some(url),
        mojang_nick: Some(clean.to_string()),
        local_file: None,
        variant,
    })
}

pub fn read_local_skin_data_url(path: &str) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    Ok(format!("data:image/png;base64,{}", B64.encode(bytes)))
}
