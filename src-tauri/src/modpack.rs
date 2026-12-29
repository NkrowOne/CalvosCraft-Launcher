use crate::config::{
    game_dir, safe_join, LauncherData, DEFAULT_FABRIC_VERSION, DEFAULT_MC_VERSION, WEB_BASE_URL,
};
use futures_util::stream::{self, StreamExt};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha512};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModpackManifest {
    pub version: String,
    pub minecraft: String,
    pub fabric_loader: String,
    pub mrpack_url: String,
    pub mrpack_sha512: Option<String>,
    pub mods_count: usize,
    pub size_mb: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModpackStatusDto {
    pub installed_version: Option<String>,
    pub latest_version: String,
    pub minecraft: String,
    pub fabric_loader: String,
    pub update_available: bool,
    pub mods_count: usize,
    pub size_mb: u64,
}

#[derive(Debug, Deserialize)]
struct MrpackIndex {
    #[serde(rename = "versionId")]
    version_id: String,
    files: Vec<MrpackFile>,
    dependencies: std::collections::HashMap<String, String>,
}

#[derive(Debug, Deserialize)]
struct MrpackFile {
    path: String,
    hashes: std::collections::HashMap<String, String>,
    downloads: Vec<String>,
}

pub fn sha512_file(path: &Path) -> Result<String, String> {
    let mut f = File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha512::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// Fetches the latest modpack manifest from minecraft.calvos.gg (with graceful fallback).
pub async fn fetch_manifest(client: &Client) -> ModpackManifest {
    let manifest_url = format!("{WEB_BASE_URL}/api/launcher/manifest.json");
    if let Ok(resp) = client
        .get(&manifest_url)
        .header("User-Agent", "CalvosCraft-Launcher/1.0")
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(m) = resp.json::<ModpackManifest>().await {
                return m;
            }
        }
    }

    // Fallback if web hasn't deployed /api/launcher/manifest.json yet
    ModpackManifest {
        version: "1.0.0".to_string(),
        minecraft: DEFAULT_MC_VERSION.to_string(),
        fabric_loader: DEFAULT_FABRIC_VERSION.to_string(),
        mrpack_url: format!("{WEB_BASE_URL}/descargas/CalvosCraft-1.0.0.mrpack"),
        mrpack_sha512: None,
        mods_count: 19,
        size_mb: 18,
    }
}

pub async fn check_modpack_status(client: &Client, state: &LauncherData) -> ModpackStatusDto {
    let manifest = fetch_manifest(client).await;
    let update_available = match (&state.installed_modpack_version, &manifest.mrpack_sha512) {
        (None, _) => true,
        (Some(v), Some(remote_sha)) => {
            v != &manifest.version || state.installed_modpack_sha512.as_deref() != Some(remote_sha)
        }
        (Some(v), None) => v != &manifest.version,
    };

    ModpackStatusDto {
        installed_version: state.installed_modpack_version.clone(),
        latest_version: manifest.version,
        minecraft: manifest.minecraft,
        fabric_loader: manifest.fabric_loader,
        update_available,
        mods_count: manifest.mods_count,
        size_mb: manifest.size_mb,
    }
}

/// Synchronizes the official CalvosCraft modpack (.mrpack) into the instance folder.
/// Removes obsolete managed modpack files while NEVER deleting user-installed extra mods, shaders, or options.
pub async fn sync_modpack<F>(
    client: &Client,
    state: &mut LauncherData,
    force: bool,
    on_progress: F,
) -> Result<(String, String), String>
where
    F: Fn(&str, f32) + Send + Sync,
{
    on_progress("Comprobando actualizaciones del modpack...", 0.02);
    let manifest = fetch_manifest(client).await;

    let up_to_date = !force
        && state.installed_modpack_version.as_deref() == Some(&manifest.version)
        && (manifest.mrpack_sha512.is_none()
            || state.installed_modpack_sha512.as_deref() == manifest.mrpack_sha512.as_deref())
        && game_dir().join("mods").exists();

    if up_to_date {
        on_progress("Modpack al día", 1.0);
        return Ok((manifest.minecraft, manifest.fabric_loader));
    }

    on_progress("Descargando paquete oficial de CalvosCraft...", 0.08);
    let mrpack_bytes = client
        .get(&manifest.mrpack_url)
        .header("User-Agent", "CalvosCraft-Launcher/1.0")
        .send()
        .await
        .map_err(|e| format!("No se pudo descargar el modpack: {e}"))?
        .error_for_status()
        .map_err(|e| format!("El servidor no encontró el modpack: {e}"))?
        .bytes()
        .await
        .map_err(|e| format!("Error leyendo modpack: {e}"))?;

    let computed_sha = hex::encode(Sha512::digest(&mrpack_bytes));
    if let Some(ref expected) = manifest.mrpack_sha512 {
        if !expected.eq_ignore_ascii_case(&computed_sha) {
            return Err("La huella SHA-512 del modpack no coincide.".into());
        }
    }

    let cursor = std::io::Cursor::new(mrpack_bytes.as_ref());
    let mut archive =
        zip::ZipArchive::new(cursor).map_err(|e| format!("Modpack .mrpack corrupto: {e}"))?;

    let index: MrpackIndex = {
        let mut idx_file = archive
            .by_name("modrinth.index.json")
            .map_err(|_| "El modpack no contiene modrinth.index.json".to_string())?;
        let mut raw = String::new();
        idx_file.read_to_string(&mut raw).map_err(|e| e.to_string())?;
        serde_json::from_str(&raw).map_err(|e| format!("Índice de modpack inválido: {e}"))?
    };

    let mc_version = index
        .dependencies
        .get("minecraft")
        .cloned()
        .unwrap_or(manifest.minecraft);
    let fabric_version = index
        .dependencies
        .get("fabric-loader")
        .cloned()
        .unwrap_or(manifest.fabric_loader);

    let root = game_dir();
    let mut new_managed: Vec<String> = Vec::new();

    // 1. Extract overrides/ (includes calvoscraft-*.jar and configureddefaults/)
    on_progress("Extrayendo configuración y mod de CalvosCraft...", 0.15);
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let name = entry.name().to_string();
        if !name.starts_with("overrides/") || entry.is_dir() {
            continue;
        }
        let rel = &name["overrides/".len()..];
        if rel.is_empty() {
            continue;
        }
        let dest = safe_join(&root, rel)?;
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut out = File::create(&dest).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
        new_managed.push(rel.to_string());
    }

    // 2. Download all Modrinth mods in parallel with SHA-512 verification
    let total = index.files.len().max(1);
    let done_counter = Arc::new(AtomicUsize::new(0));
    let on_progress_ref = &on_progress;

    let download_tasks: Vec<(String, String, Option<String>)> = index
        .files
        .into_iter()
        .filter_map(|f| {
            let url = f.downloads.first()?.clone();
            let sha512 = f.hashes.get("sha512").cloned();
            Some((f.path, url, sha512))
        })
        .collect();

    for (rel, _, _) in &download_tasks {
        new_managed.push(rel.clone());
    }

    let results: Vec<Result<(), String>> = stream::iter(download_tasks)
        .map(|(rel, url, expected_sha)| {
            let client = client.clone();
            let root = root.clone();
            let done_counter = done_counter.clone();
            async move {
                let dest = safe_join(&root, &rel)?;
                let already_ok = if dest.is_file() {
                    match &expected_sha {
                        Some(exp) => sha512_file(&dest)
                            .map(|h| h.eq_ignore_ascii_case(exp))
                            .unwrap_or(false),
                        None => true,
                    }
                } else {
                    false
                };

                if !already_ok {
                    if let Some(parent) = dest.parent() {
                        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                    }
                    let bytes = client
                        .get(&url)
                        .header("User-Agent", "CalvosCraft-Launcher/1.0")
                        .send()
                        .await
                        .map_err(|e| format!("Error descargando {rel}: {e}"))?
                        .error_for_status()
                        .map_err(|e| format!("Error HTTP en {rel}: {e}"))?
                        .bytes()
                        .await
                        .map_err(|e| format!("Error leyendo {rel}: {e}"))?;

                    if let Some(ref exp) = expected_sha {
                        let actual = hex::encode(Sha512::digest(&bytes));
                        if !actual.eq_ignore_ascii_case(exp) {
                            return Err(format!("Archivo corrupto (SHA-512): {rel}"));
                        }
                    }

                    let mut f = File::create(&dest).map_err(|e| e.to_string())?;
                    f.write_all(&bytes).map_err(|e| e.to_string())?;
                }

                let finished = done_counter.fetch_add(1, Ordering::Relaxed) + 1;
                let pct = 0.20 + (finished as f32 / total as f32) * 0.75;
                on_progress_ref(&format!("Verificando mods ({finished}/{total})..."), pct);
                Ok(())
            }
        })
        .buffer_unordered(8)
        .collect()
        .await;

    for r in results {
        r?;
    }

    // 3. Remove obsolete managed files from previous modpack versions (preserving user's extra mods!)
    let keep: HashSet<&str> = new_managed.iter().map(|s| s.as_str()).collect();
    for old in &state.managed_modpack_files {
        if !keep.contains(old.as_str()) {
            if let Ok(p) = safe_join(&root, old) {
                let _ = fs::remove_file(p);
            }
        }
    }

    state.installed_modpack_version = Some(index.version_id);
    state.installed_modpack_sha512 = Some(computed_sha);
    state.managed_modpack_files = new_managed;

    on_progress("Modpack actualizado y verificado", 1.0);
    Ok((mc_version, fabric_version))
}
