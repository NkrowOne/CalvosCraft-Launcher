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

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct AdoptiumPackage {
    link: String,
    name: String,
    checksum: String,
}

#[derive(Debug, Deserialize)]
struct GhRelease {
    assets: Vec<GhAsset>,
}

#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    /// "sha256:…", calculated by GitHub
    digest: Option<String>,
}

/// The newest one for this system: a version comes out for some of them before the others.
fn pick_java(releases: &[GhRelease], arch: &str, os: &str) -> Option<AdoptiumPackage> {
    let prefix = format!("OpenJDK25U-jre_{arch}_{os}_hotspot_");
    releases.iter().flat_map(|r| &r.assets).find_map(|a| {
        let right = a.name.starts_with(&prefix) && (a.name.ends_with(".zip") || a.name.ends_with(".tar.gz"));
        let checksum = a.digest.as_deref()?.strip_prefix("sha256:")?;
        right.then(|| AdoptiumPackage {
            link: a.browser_download_url.clone(),
            name: a.name.clone(),
            checksum: checksum.to_string(),
        })
    })
}

/// The service of Adoptium is in Cloudflare, and Spanish providers block it during football matches. The files are
/// in GitHub, and it can also be asked there.
async fn find_java(client: &Client, arch: &str, os: &str) -> Result<AdoptiumPackage, String> {
    let url = format!("https://api.adoptium.net/v3/assets/latest/25/hotspot?architecture={arch}&image_type=jre&os={os}&vendor=eclipse");
    let error = match get_json::<Vec<AdoptiumAsset>>(client, &url, "el servicio de Java").await {
        Ok(assets) => match assets.into_iter().next() {
            Some(asset) => return Ok(asset.binary.package),
            None => "Java 25 no está disponible para este sistema.".to_string(),
        },
        Err(e) => e,
    };
    find_java_in_github(client, arch, os).await.ok_or(error)
}

async fn find_java_in_github(client: &Client, arch: &str, os: &str) -> Option<AdoptiumPackage> {
    let url = "https://api.github.com/repos/adoptium/temurin25-binaries/releases?per_page=10";
    let releases: Vec<GhRelease> = get_json(client, url, "GitHub").await.ok()?;
    pick_java(&releases, arch, os)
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

    let pkg = find_java(client, arch, os).await?;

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java_is_picked_for_this_system() {
        let releases: Vec<GhRelease> = serde_json::from_str(
            r#"[{"assets":[{"name":"OpenJDK25U-jre_x64_linux_hotspot_25.0.3_9.tar.gz","browser_download_url":"l3","digest":"sha256:cc"}]},
            {"assets":[{"name":"OpenJDK25U-jdk_x64_windows_hotspot_25.0.2_10.zip","browser_download_url":"jdk","digest":"sha256:dd"},
            {"name":"OpenJDK25U-jre_x64_windows_hotspot_25.0.2_10.msi","browser_download_url":"msi","digest":"sha256:ee"},
            {"name":"OpenJDK25U-jre_x64_windows_hotspot_25.0.2_10.zip","browser_download_url":"w2","digest":"sha256:aa"}]}]"#,
        )
        .unwrap();
        let link = |arch, os| pick_java(&releases, arch, os).map(|p| (p.link, p.checksum));
        assert_eq!(link("x64", "windows"), Some(("w2".into(), "aa".into())));
        assert_eq!(link("x64", "linux"), Some(("l3".into(), "cc".into())));
        assert_eq!(link("aarch64", "mac"), None);
    }

    /// Needs internet: `cargo test -- --ignored`
    #[tokio::test]
    #[ignore]
    async fn github_offers_the_same_java() {
        let client = crate::net::client();
        for (arch, os) in [("x64", "windows"), ("aarch64", "mac"), ("x64", "linux")] {
            let url = format!("https://api.adoptium.net/v3/assets/latest/25/hotspot?architecture={arch}&image_type=jre&os={os}&vendor=eclipse");
            let official: Vec<AdoptiumAsset> = get_json(&client, &url, "Adoptium").await.unwrap();
            assert_eq!(find_java_in_github(&client, arch, os).await.as_ref(), Some(&official[0].binary.package));
        }
    }
}
