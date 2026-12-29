use crate::config::{skins_dir, SkinInfo};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use reqwest::multipart::{Form, Part};
use reqwest::Client;
use std::fs;
use std::path::Path;

/// Validates that bytes are a PNG with 64x64 or 64x32 dimensions (standard Minecraft skin).
pub fn validate_skin_png(bytes: &[u8]) -> Result<(), String> {
    if bytes.len() < 24 || &bytes[0..8] != b"\x89PNG\r\n\x1a\n" {
        return Err("El archivo no es una imagen PNG válida.".into());
    }
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    if width != 64 || (height != 64 && height != 32) {
        return Err(format!(
            "La skin debe medir 64×64 o 64×32 píxeles (la tuya mide {width}×{height})."
        ));
    }
    Ok(())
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
        .map_err(|e| format!("No se pudo leer el archivo de skin: {e}"))?;
    validate_skin_png(&bytes)?;

    let local_dest = skins_dir().join(format!("{account_id}.png"));
    fs::write(&local_dest, &bytes)
        .map_err(|e| format!("No se pudo guardar copia local de la skin: {e}"))?;

    let normalized_variant = if variant == "slim" { "slim" } else { "classic" };

    // Upload to MineSkin API to obtain a public textures.minecraft.net URL
    let part = Part::bytes(bytes)
        .file_name("skin.png")
        .mime_str("image/png")
        .map_err(|e| e.to_string())?;
    let form = Form::new()
        .text("variant", normalized_variant.to_string())
        .text("visibility", "1") // unlisted
        .part("file", part);

    let resp = client
        .post("https://api.mineskin.org/generate/upload")
        .header("User-Agent", "CalvosCraft-Launcher/1.0")
        .multipart(form)
        .send()
        .await
        .map_err(|e| format!("Error subiendo skin a MineSkin: {e}"))?;

    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("Error leyendo respuesta de MineSkin: {e}"))?;

    let texture_url = body
        .pointer("/data/texture/url")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| {
            let err = body["error"].as_str().unwrap_or("Error desconocido");
            format!("MineSkin no pudo procesar la skin: {err}")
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
        return Err("Escribe un nombre de jugador válido (3-16 caracteres).".into());
    }

    let profile_url = format!(
        "https://api.mojang.com/users/profiles/minecraft/{}",
        urlencoding::encode(clean)
    );
    let resp = client
        .get(&profile_url)
        .header("User-Agent", "CalvosCraft-Launcher/1.0")
        .send()
        .await
        .map_err(|e| format!("Error consultando Mojang: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("No existe ningún jugador oficial llamado «{clean}»."));
    }

    let basic: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    let id = basic["id"]
        .as_str()
        .ok_or_else(|| "Mojang no devolvió UUID".to_string())?;

    let session_url = format!("https://sessionserver.mojang.com/session/minecraft/profile/{id}");
    let session: serde_json::Value = client
        .get(&session_url)
        .header("User-Agent", "CalvosCraft-Launcher/1.0")
        .send()
        .await
        .map_err(|e| format!("Error consultando textura de Mojang: {e}"))?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    let props = session["properties"]
        .as_array()
        .ok_or_else(|| "El jugador no tiene textura configurada".to_string())?;
    let tex_b64 = props
        .iter()
        .find(|p| p["name"].as_str() == Some("textures"))
        .and_then(|p| p["value"].as_str())
        .ok_or_else(|| "No se encontró propiedad de textura".to_string())?;

    let decoded = B64
        .decode(tex_b64)
        .map_err(|e| format!("Error decodificando textura: {e}"))?;
    let tex_json: serde_json::Value =
        serde_json::from_slice(&decoded).map_err(|e| e.to_string())?;

    let url = tex_json
        .pointer("/textures/SKIN/url")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| "Este jugador usa la skin por defecto.".to_string())?;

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
