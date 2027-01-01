use crate::config::{
    data_dir, game_dir, safe_join, LauncherData, DEFAULT_FABRIC_VERSION, DEFAULT_MC_VERSION, WEB_BASE_URL,
};
use crate::net::{download, download_all, get_json, write_atomic, Hash, Item};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha512};
use std::collections::HashSet;
use std::fs;
use std::io::Read;
use std::path::Path;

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

/// The web may be configured without `https://`, and an address without it cannot be downloaded.
fn full_address(url: &str) -> String {
    let url = url.trim();
    if url.starts_with("https://") || url.starts_with("http://") {
        url.to_string()
    } else if url.starts_with('/') {
        format!("{WEB_BASE_URL}{url}")
    } else {
        format!("https://{url}")
    }
}

/// What the web announces, or `None` if it cannot be reached.
async fn fetch_manifest(client: &Client) -> Option<ModpackManifest> {
    let url = format!("{WEB_BASE_URL}/api/launcher/manifest.json");
    let mut manifest: ModpackManifest = get_json(client, &url, "la web de CalvosCraft").await.ok()?;
    manifest.mrpack_url = full_address(&manifest.mrpack_url);
    Some(manifest)
}

/// For a first installation when the web does not have the manifest.
fn first_manifest() -> ModpackManifest {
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

/// Minecraft and Fabric of what is installed. Version 1.0.0 did not save them, and only had these.
fn installed_versions(state: &LauncherData) -> (String, String) {
    let or = |saved: &Option<String>, default: &str| saved.clone().unwrap_or_else(|| default.to_string());
    (
        or(&state.installed_minecraft, DEFAULT_MC_VERSION),
        or(&state.installed_fabric, DEFAULT_FABRIC_VERSION),
    )
}

/// All the mods of the last installation are still in their place.
fn mods_present(root: &Path, state: &LauncherData) -> bool {
    let mut mods = state.managed_modpack_files.iter().filter(|f| f.starts_with("mods/")).peekable();
    mods.peek().is_some() && mods.all(|f| safe_join(root, f).is_ok_and(|p| p.is_file()))
}

pub async fn check_modpack_status(client: &Client, state: &LauncherData) -> ModpackStatusDto {
    let Some(manifest) = fetch_manifest(client).await else {
        let (minecraft, fabric_loader) = installed_versions(state);
        let first = first_manifest();
        return ModpackStatusDto {
            installed_version: state.installed_modpack_version.clone(),
            latest_version: state.installed_modpack_version.clone().unwrap_or(first.version),
            minecraft,
            fabric_loader,
            update_available: state.installed_modpack_version.is_none(),
            mods_count: first.mods_count,
            size_mb: first.size_mb,
        };
    };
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
    F: Fn(&str, f32) + Sync,
{
    on_progress("Comprobando actualizaciones…", 0.02);
    let root = game_dir();
    let installed = state.installed_modpack_version.is_some() && mods_present(&root, state);
    let manifest = match fetch_manifest(client).await {
        Some(manifest) => manifest,
        None if installed && !force => {
            on_progress("Sin conexión con la web. Se usará la versión instalada", 1.0);
            return Ok(installed_versions(state));
        }
        None if state.installed_modpack_version.is_some() => {
            return Err("No se ha podido conectar con la web de CalvosCraft. Inténtalo dentro de unos minutos.".into());
        }
        None => first_manifest(),
    };

    let up_to_date = !force
        && installed
        && state.installed_modpack_version.as_deref() == Some(&manifest.version)
        && (manifest.mrpack_sha512.is_none()
            || state.installed_modpack_sha512.as_deref() == manifest.mrpack_sha512.as_deref());

    if up_to_date {
        on_progress("Mods actualizados", 1.0);
        return Ok((manifest.minecraft, manifest.fabric_loader));
    }

    on_progress("Descargando CalvosCraft…", 0.08);
    let package = data_dir().join("CalvosCraft.mrpack");
    let hash = manifest.mrpack_sha512.clone().map(Hash::Sha512);
    download(client, &manifest.mrpack_url, &package, hash.as_ref(), &|done| {
        on_progress("Descargando CalvosCraft…", 0.08 + done * 0.52) // Our mod is most of what each update brings
    })
    .await?;
    let mrpack_bytes = fs::read(&package).map_err(|e| format!("No se ha podido leer el modpack: {e}"))?;
    let _ = fs::remove_file(&package);
    let computed_sha = hex::encode(Sha512::digest(&mrpack_bytes));

    let cursor = std::io::Cursor::new(mrpack_bytes.as_slice());
    let mut archive =
        zip::ZipArchive::new(cursor).map_err(|e| format!("El modpack no es válido: {e}"))?;

    let index: MrpackIndex = {
        let mut idx_file = archive
            .by_name("modrinth.index.json")
            .map_err(|_| "El modpack no es válido: falta el índice".to_string())?;
        let mut raw = String::new();
        idx_file.read_to_string(&mut raw).map_err(|e| e.to_string())?;
        serde_json::from_str(&raw).map_err(|e| format!("El modpack no es válido: {e}"))?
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

    let mut new_managed: Vec<String> = Vec::new();

    // 1. Extract overrides/ (includes calvoscraft-*.jar and configureddefaults/)
    on_progress("Instalando la configuración…", 0.60);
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
        let mut bytes = Vec::new();
        entry
            .read_to_end(&mut bytes)
            .and_then(|_| write_atomic(&dest, &bytes, false))
            .map_err(|e| format!("No se ha podido instalar {rel}: {e}"))?;
        new_managed.push(rel.to_string());
    }

    // 2. Download all Modrinth mods in parallel with SHA-512 verification
    let mut mods: Vec<Item> = Vec::new();
    for file in index.files {
        let (Some(url), Some(sha512)) = (file.downloads.first(), file.hashes.get("sha512")) else {
            return Err(format!("El modpack no indica de dónde descargar {}.", file.path));
        };
        mods.push(Item { url: url.clone(), dest: safe_join(&root, &file.path)?, hash: Hash::Sha512(sha512.clone()) });
        new_managed.push(file.path);
    }
    let total = mods.len();
    download_all(client, mods, 8, &|done| {
        on_progress(&format!("Descargando mods ({done}/{total})…"), 0.65 + (done as f32 / total as f32) * 0.30)
    })
    .await?;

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
    state.installed_minecraft = Some(mc_version.clone());
    state.installed_fabric = Some(fabric_version.clone());
    state.managed_modpack_files = new_managed;

    on_progress("Mods actualizados", 1.0);
    Ok((mc_version, fabric_version))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_package_address_always_says_how_to_reach_it() {
        let whole = "https://minecraft.calvos.gg/descargas/a.mrpack";
        for url in [whole, "minecraft.calvos.gg/descargas/a.mrpack", "/descargas/a.mrpack"] {
            assert_eq!(full_address(url), whole);
        }
    }

    #[test]
    fn a_missing_mod_means_installing_again() {
        let root = std::env::temp_dir().join(format!("calvoscraft-{}", uuid::Uuid::new_v4()));
        let mut state = LauncherData::default();
        assert!(!mods_present(&root, &state));
        state.managed_modpack_files = vec!["config/a.json".into(), "mods/a.jar".into(), "mods/b.jar".into()];
        for name in ["mods/a.jar", "mods/b.jar"] {
            assert!(!mods_present(&root, &state));
            write_atomic(&root.join(name), b"x", false).unwrap();
        }
        assert!(mods_present(&root, &state));
        fs::remove_dir_all(root).unwrap();
    }

    /// As when the game closes: the previous mods stay until the new ones are complete, and what the player added is not touched.
    #[tokio::test]
    #[ignore = "needs the internet"]
    async fn an_update_keeps_what_belongs_to_the_player() {
        let client = crate::net::client();
        let root = game_dir();
        for name in ["mods/mio.jar", "mods/viejo.jar", "options.txt"] {
            write_atomic(&root.join(name), b"x", false).unwrap();
        }
        let mut state = LauncherData {
            installed_modpack_version: Some("0".into()),
            managed_modpack_files: vec!["mods/viejo.jar".into()],
            ..Default::default()
        };
        assert!(check_modpack_status(&client, &state).await.update_available);
        sync_modpack(&client, &mut state, false, |_, _| {}).await.unwrap();
        assert!(!check_modpack_status(&client, &state).await.update_available);
        assert!(mods_present(&root, &state));
        assert!(root.join("mods/mio.jar").exists() && !root.join("mods/viejo.jar").exists());
        assert_eq!(fs::read(root.join("options.txt")).unwrap(), b"x");
    }
}
