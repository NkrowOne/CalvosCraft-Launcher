use crate::config::{skins_dir, SavedSkin, SkinInfo};
use crate::net::{get_json, write_atomic};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use reqwest::multipart::{Form, Part};
use reqwest::Client;
use serde::Serialize;
use serde_json::Value;
use std::fs;
use std::io::Cursor;
use std::path::Path;
use std::time::Duration;

/// Longest name of a saved skin, in characters
pub const MAX_NAME: usize = 32;
/// A 64x64 image is a few KB: a larger file is something else
const MAX_BYTES: u64 = 1024 * 1024;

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

/// Thin arms leave empty the strip that only wide ones use. The old 64x32 format has no thin arms.
fn arms_of(png: &[u8]) -> &'static str {
    let read = || -> Option<bool> {
        let mut decoder = png::Decoder::new(Cursor::new(png));
        decoder.set_transformations(png::Transformations::ALPHA | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info().ok()?;
        let mut pixels = vec![0; reader.output_buffer_size()?];
        let info = reader.next_frame(&mut pixels).ok()?;
        let channels = info.color_type.samples();
        Some(info.height == 64 && (20..32).all(|y| pixels[y * info.line_size + 54 * channels + channels - 1] == 0))
    };
    if read() == Some(true) { "slim" } else { "classic" }
}

/// Reads a skin the player has chosen. Nothing leaves the computer until it is used.
fn read_skin(path: &Path) -> Result<Vec<u8>, String> {
    let size = fs::metadata(path).map_err(|e| format!("No se ha podido leer el archivo: {e}"))?.len();
    if size > MAX_BYTES {
        return Err("El archivo ocupa demasiado para ser una skin.".into());
    }
    let bytes = fs::read(path).map_err(|e| format!("No se ha podido leer el archivo: {e}"))?;
    validate_skin_png(&bytes)?;
    Ok(bytes)
}

#[derive(Debug, Default, Serialize)]
pub struct AddedSkins {
    pub library: Vec<SavedSkin>,
    /// The saved skin of each file, new or not, in the order they were chosen
    pub ids: Vec<String>,
    /// How many of them were already saved
    pub repeated: usize,
    /// One sentence for each file that is not a skin
    pub errors: Vec<String>,
}

/// Saves the files in the library, before the ones already there. The same image is not saved twice.
pub fn add_files(library: &mut Vec<SavedSkin>, files: &[String]) -> AddedSkins {
    let mut added = AddedSkins::default();
    let mut known: Vec<(String, Vec<u8>)> = library
        .iter()
        .filter_map(|s| Some((s.id.clone(), fs::read(s.skin.local_file.as_ref()?).ok()?)))
        .collect();
    let mut fresh = Vec::new();
    for file in files {
        let path = Path::new(file);
        let saved = read_skin(path).and_then(|bytes| {
            if let Some((id, _)) = known.iter().find(|(_, b)| *b == bytes) {
                added.repeated += 1;
                return Ok(id.clone());
            }
            let id = uuid::Uuid::new_v4().to_string();
            let copy = skins_dir().join(format!("{id}.png"));
            write_atomic(&copy, &bytes, false).map_err(|e| format!("No se ha podido guardar la skin: {e}"))?;
            let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Skin personalizada");
            fresh.push(SavedSkin {
                id: id.clone(),
                name: name.trim().chars().take(MAX_NAME).collect(),
                skin: SkinInfo {
                    source: "custom".into(),
                    local_file: Some(copy.to_string_lossy().into_owned()),
                    variant: arms_of(&bytes).into(),
                    ..Default::default()
                },
                created_at: chrono::Utc::now().timestamp(),
            });
            known.push((id.clone(), bytes));
            Ok(id)
        });
        match saved {
            Ok(id) => added.ids.push(id),
            Err(e) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                added.errors.push(format!("«{name}»: {e}"));
            }
        }
    }
    library.splice(0..0, fresh);
    added.library = library.clone();
    added
}

/// Uploads a skin saved from a file to MineSkin so it gets a real signed Mojang texture URL.
/// SkinRestorer on CalvosCraft then applies that URL so EVERYONE (Java + Bedrock) sees the skin.
pub async fn sign_saved(client: &Client, skin: &SkinInfo) -> Result<String, String> {
    let file = skin.local_file.as_deref().ok_or("Falta el archivo de esta skin. Elimínala y añádela de nuevo.")?;
    let bytes = read_skin(Path::new(file))?;
    sign_skin(client, &bytes, &skin.variant).await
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A skin with every pixel painted, or with the strip of the wide arms empty
    fn skin(height: u32, thin: bool, shade: u8) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, 64, height);
        encoder.set_color(png::ColorType::Rgba);
        let mut pixels = vec![shade; (64 * height * 4) as usize];
        for y in 20..32 {
            for x in 54..56 {
                pixels[(y * 64 + x) * 4 + 3] = if thin { 0 } else { 255 };
            }
        }
        encoder.write_header().unwrap().write_image_data(&pixels).unwrap();
        out
    }

    fn file(name: &str, bytes: &[u8]) -> String {
        let path = std::env::temp_dir().join(format!("skins-{}", uuid::Uuid::new_v4())).join(name);
        write_atomic(&path, bytes, false).unwrap();
        path.to_string_lossy().into_owned()
    }

    #[test]
    fn the_arms_come_from_the_image() {
        assert_eq!(arms_of(&skin(64, false, 200)), "classic");
        assert_eq!(arms_of(&skin(64, true, 200)), "slim");
        assert_eq!(arms_of(&skin(32, true, 200)), "classic");
        assert_eq!(arms_of(b"nada"), "classic");
    }

    #[test]
    fn several_files_are_saved_at_once_without_repeating_any() {
        let mut library = Vec::new();
        let first = add_files(&mut library, &[file("vieja.png", &skin(64, false, 9))]);
        let files = [
            file("ancha.png", &skin(64, false, 1)),
            file("no-es-una-skin.png", b"nada"),
            file(&format!("{}.png", "ñ".repeat(40)), &skin(64, true, 2)),
            file("otra vez.png", &skin(64, false, 9)),
            file("copia.png", &skin(64, false, 1)),
        ];
        let added = add_files(&mut library, &files);
        let names: Vec<_> = library.iter().map(|s| (s.name.as_str(), s.skin.variant.as_str())).collect();
        assert_eq!(names, [("ancha", "classic"), ("ñ".repeat(32).as_str(), "slim"), ("vieja", "classic")]);
        assert_eq!(added.repeated, 2);
        assert_eq!(added.ids, [&library[0].id, &library[1].id, &first.ids[0], &library[0].id].map(String::clone));
        assert_eq!(added.errors, ["«no-es-una-skin.png»: El archivo no es una imagen PNG."]);
        assert!(library.iter().all(|s| s.skin.url.is_none() && Path::new(s.skin.local_file.as_ref().unwrap()).exists()));
    }
}
