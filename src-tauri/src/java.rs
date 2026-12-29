use crate::config::runtime_dir;
use crate::net::{download, get_json, Hash};
use reqwest::Client;
use serde::Deserialize;
use std::fs::{self, File};
use std::path::{Path, PathBuf};

/// Written last: without it, the extraction was cut and has to be done again.
const COMPLETE: &str = ".completo";

#[derive(Debug, Deserialize)]
struct AdoptiumAsset {
    binary: AdoptiumBinary,
}

#[derive(Debug, Deserialize)]
struct AdoptiumBinary {
    package: AdoptiumPackage,
}

#[derive(Debug, Clone, Deserialize)]
struct AdoptiumPackage {
    link: String,
    name: String,
    checksum: String,
}

fn find_java_binary(root: &Path) -> Option<PathBuf> {
    let bin_name = if cfg!(target_os = "windows") {
        "javaw.exe"
    } else {
        "java"
    };

    // Direct or nested inside Adoptium jdk-25... folder
    let candidates = [
        root.join("bin").join(bin_name),
        root.join("Contents/Home/bin").join(bin_name),
    ];
    for c in &candidates {
        if c.is_file() {
            return Some(c.clone());
        }
    }

    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                for sub in ["bin", "Contents/Home/bin"] {
                    let cand = p.join(sub).join(bin_name);
                    if cand.is_file() {
                        return Some(cand);
                    }
                }
            }
        }
    }
    None
}

pub async fn ensure_java_25<F>(
    client: &Client,
    override_path: Option<&str>,
    on_progress: F,
) -> Result<PathBuf, String>
where
    F: Fn(&str, f32) + Sync,
{
    if let Some(custom) = override_path {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            if p.is_file() {
                return Ok(p);
            }
        }
    }

    let jre_root = runtime_dir().join("java-25");
    let complete = jre_root.join(COMPLETE);
    if complete.is_file() {
        if let Some(existing) = find_java_binary(&jre_root) {
            return Ok(existing);
        }
    }

    on_progress("Buscando Java 25…", 0.05);

    let os = if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "mac"
    } else {
        "linux"
    };

    let arch = if cfg!(target_arch = "aarch64") {
        "aarch64"
    } else {
        "x64"
    };

    let api_url = format!(
        "https://api.adoptium.net/v3/assets/latest/25/hotspot?architecture={arch}&image_type=jre&os={os}&vendor=eclipse"
    );

    let assets: Vec<AdoptiumAsset> = get_json(client, &api_url, "el servicio de Java").await?;

    let pkg = assets
        .first()
        .ok_or_else(|| "Java 25 no está disponible para este sistema.".to_string())?
        .binary
        .package
        .clone();

    on_progress("Descargando Java 25…", 0.15);

    let archive_path = runtime_dir().join(&pkg.name);
    let hash = Hash::Sha256(pkg.checksum.clone());
    download(client, &pkg.link, &archive_path, Some(&hash), &|done| {
        on_progress("Descargando Java 25…", 0.15 + done * 0.65)
    })
    .await?;

    on_progress("Instalando Java 25…", 0.85);
    let _ = fs::remove_dir_all(&jre_root);
    fs::create_dir_all(&jre_root).map_err(|e| format!("No se ha podido instalar Java: {e}"))?;

    if pkg.name.ends_with(".zip") {
        let f = File::open(&archive_path).map_err(|e| e.to_string())?;
        let mut zip = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
        zip.extract(&jre_root)
            .map_err(|e| format!("No se ha podido instalar Java: {e}"))?;
    } else {
        let f = File::open(&archive_path).map_err(|e| e.to_string())?;
        let gz = flate2::read::GzDecoder::new(f);
        let mut archive = tar::Archive::new(gz);
        archive
            .unpack(&jre_root)
            .map_err(|e| format!("No se ha podido instalar Java: {e}"))?;
    }

    let _ = fs::remove_file(&archive_path);

    let bin = find_java_binary(&jre_root)
        .ok_or_else(|| "No se ha podido instalar Java: el paquete está incompleto".to_string())?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = fs::metadata(&bin) {
            let mut perms = meta.permissions();
            perms.set_mode(0o755);
            let _ = fs::set_permissions(&bin, perms);
        }
    }

    fs::write(&complete, &pkg.name).map_err(|e| format!("No se ha podido instalar Java: {e}"))?;
    on_progress("Java 25 instalado", 1.0);
    Ok(bin)
}
