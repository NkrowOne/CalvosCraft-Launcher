use crate::auth::{clear_launch_session, write_launch_session};
use crate::config::{data_dir, game_dir, Account, AccountKind, LauncherSettings, SERVER_HOST, SERVER_PORT};
use futures_util::stream::{self, StreamExt};
use reqwest::Client;
use serde::Serialize;
use sha1::{Digest, Sha1};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

/// The mod reads the launch session when the game starts loading. After this long, nobody will.
const SESSION_MAX_LIFE: Duration = Duration::from_secs(5 * 60);

#[derive(Debug, Clone, Serialize)]
pub struct LaunchProgress {
    pub stage: String,
    pub message: String,
    pub percent: f32,
}

fn current_os_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "osx"
    } else {
        "linux"
    }
}

fn rules_allow(rules: Option<&Vec<serde_json::Value>>) -> bool {
    let Some(rules) = rules else {
        return true;
    };
    let os = current_os_name();
    let mut allowed = false;
    for rule in rules {
        let action = rule["action"].as_str().unwrap_or("allow");
        let os_match = match rule.get("os").and_then(|o| o.get("name")).and_then(|n| n.as_str()) {
            Some(name) => name == os,
            None => true,
        };
        let features_present = rule.get("features").is_some();
        if os_match && !features_present {
            allowed = action == "allow";
        }
    }
    allowed
}

fn sha1_matches(path: &Path, expected: &str) -> bool {
    let Ok(mut f) = File::open(path) else {
        return false;
    };
    let mut hasher = Sha1::new();
    let mut buf = [0u8; 65536];
    loop {
        match f.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => hasher.update(&buf[..n]),
            Err(_) => return false,
        }
    }
    hex::encode(hasher.finalize()).eq_ignore_ascii_case(expected)
}

async fn download_if_needed(
    client: &Client,
    url: &str,
    dest: &Path,
    expected_sha1: Option<&str>,
) -> Result<(), String> {
    if dest.is_file() {
        match expected_sha1 {
            Some(sha) if sha1_matches(dest, sha) => return Ok(()),
            None => return Ok(()),
            _ => {}
        }
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let bytes = client
        .get(url)
        .header("User-Agent", "CalvosCraft-Launcher/1.0")
        .send()
        .await
        .map_err(|e| format!("Error descargando {url}: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Error HTTP descargando {url}: {e}"))?
        .bytes()
        .await
        .map_err(|e| format!("Error leyendo {url}: {e}"))?;

    let mut f = File::create(dest).map_err(|e| e.to_string())?;
    f.write_all(&bytes).map_err(|e| e.to_string())?;
    Ok(())
}

fn maven_coords_to_path(name: &str) -> Option<String> {
    let parts: Vec<&str> = name.split(':').collect();
    if parts.len() < 3 {
        return None;
    }
    let group = parts[0].replace('.', "/");
    let artifact = parts[1];
    let version = parts[2];
    let classifier = if parts.len() >= 4 {
        format!("-{}", parts[3])
    } else {
        String::new()
    };
    Some(format!("{group}/{artifact}/{version}/{artifact}-{version}{classifier}.jar"))
}

pub async fn prepare_and_launch(
    app: &AppHandle,
    client: &Client,
    java_bin: &Path,
    mc_version: &str,
    fabric_version: &str,
    account: &Account,
    settings: &LauncherSettings,
) -> Result<u32, String> {
    let emit = |stage: &str, message: &str, percent: f32| {
        let _ = app.emit(
            "launch-progress",
            LaunchProgress {
                stage: stage.to_string(),
                message: message.to_string(),
                percent,
            },
        );
    };

    let mc_root = data_dir().join("minecraft");
    let libraries_dir = mc_root.join("libraries");
    let assets_dir = mc_root.join("assets");
    let versions_dir = mc_root.join("versions");
    let natives_dir = versions_dir.join(format!("{mc_version}-natives"));
    for d in [&libraries_dir, &assets_dir, &versions_dir, &natives_dir] {
        fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }

    // 1. Fetch Mojang Version JSON
    emit("minecraft", &format!("Preparando Minecraft {mc_version}..."), 0.05);
    let version_json_path = versions_dir.join(format!("{mc_version}.json"));
    let version_json: serde_json::Value = if version_json_path.is_file() {
        serde_json::from_str(&fs::read_to_string(&version_json_path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?
    } else {
        let manifest: serde_json::Value = client
            .get("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json")
            .send()
            .await
            .map_err(|e| format!("Error consultando Mojang: {e}"))?
            .json()
            .await
            .map_err(|e| e.to_string())?;

        let ver_url = manifest["versions"]
            .as_array()
            .and_then(|arr| arr.iter().find(|v| v["id"].as_str() == Some(mc_version)))
            .and_then(|v| v["url"].as_str())
            .ok_or_else(|| format!("No se encontró Minecraft {mc_version} en Mojang."))?;

        let raw = client
            .get(ver_url)
            .send()
            .await
            .map_err(|e| e.to_string())?
            .text()
            .await
            .map_err(|e| e.to_string())?;
        fs::write(&version_json_path, &raw).map_err(|e| e.to_string())?;
        serde_json::from_str(&raw).map_err(|e| e.to_string())?
    };

    // 2. Fetch Fabric Loader Profile JSON
    emit("fabric", &format!("Preparando Fabric {fabric_version}..."), 0.12);
    let fabric_json_path = versions_dir.join(format!("fabric-{mc_version}-{fabric_version}.json"));
    let fabric_json: serde_json::Value = if fabric_json_path.is_file() {
        serde_json::from_str(&fs::read_to_string(&fabric_json_path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?
    } else {
        let url = format!(
            "https://meta.fabricmc.net/v2/versions/loader/{mc_version}/{fabric_version}/profile/json"
        );
        let raw = client
            .get(&url)
            .header("User-Agent", "CalvosCraft-Launcher/1.0")
            .send()
            .await
            .map_err(|e| format!("Error consultando Fabric Meta: {e}"))?
            .error_for_status()
            .map_err(|e| format!("Fabric Meta devolvió error: {e}"))?
            .text()
            .await
            .map_err(|e| e.to_string())?;
        fs::write(&fabric_json_path, &raw).map_err(|e| e.to_string())?;
        serde_json::from_str(&raw).map_err(|e| e.to_string())?
    };

    // 3. Download Client JAR
    emit("minecraft", &format!("Descargando cliente de Minecraft {mc_version}..."), 0.18);
    let client_jar = versions_dir.join(format!("{mc_version}.jar"));
    if let Some(dl) = version_json.pointer("/downloads/client") {
        let url = dl["url"].as_str().ok_or("Sin URL de client.jar")?;
        let sha1 = dl["sha1"].as_str();
        download_if_needed(client, url, &client_jar, sha1).await?;
    }

    // 4. Collect Libraries (Vanilla + Fabric)
    let mut classpath_entries: Vec<PathBuf> = Vec::new();
    let mut seen_coords: HashSet<String> = HashSet::new();
    let mut lib_downloads: Vec<(String, PathBuf, Option<String>)> = Vec::new();

    // Fabric libraries take precedence in classpath
    if let Some(libs) = fabric_json["libraries"].as_array() {
        for lib in libs {
            let Some(name) = lib["name"].as_str() else { continue };
            let Some(rel) = maven_coords_to_path(name) else { continue };
            let group_artifact = name.split(':').take(2).collect::<Vec<_>>().join(":");
            seen_coords.insert(group_artifact);
            let base = lib["url"]
                .as_str()
                .unwrap_or("https://maven.fabricmc.net/");
            let url = format!("{}{}", base.trim_end_matches('/'), format!("/{rel}"));
            let dest = libraries_dir.join(&rel);
            classpath_entries.push(dest.clone());
            lib_downloads.push((url, dest, None));
        }
    }

    if let Some(libs) = version_json["libraries"].as_array() {
        for lib in libs {
            if !rules_allow(lib["rules"].as_array()) {
                continue;
            }
            if let Some(name) = lib["name"].as_str() {
                let group_artifact = name.split(':').take(2).collect::<Vec<_>>().join(":");
                if seen_coords.contains(&group_artifact) {
                    continue;
                }
            }
            if let Some(artifact) = lib.pointer("/downloads/artifact") {
                if let (Some(url), Some(path)) = (artifact["url"].as_str(), artifact["path"].as_str()) {
                    let sha1 = artifact["sha1"].as_str().map(|s| s.to_string());
                    let dest = libraries_dir.join(path);
                    classpath_entries.push(dest.clone());
                    lib_downloads.push((url.to_string(), dest, sha1));
                }
            }
        }
    }
    classpath_entries.push(client_jar.clone());

    let total_libs = lib_downloads.len().max(1);
    let lib_done = Arc::new(AtomicUsize::new(0));
    emit("libraries", &format!("Descargando librerías (0/{total_libs})..."), 0.25);

    let lib_results: Vec<Result<(), String>> = stream::iter(lib_downloads)
        .map(|(url, dest, sha1)| {
            let client = client.clone();
            let lib_done = lib_done.clone();
            let app = app.clone();
            async move {
                download_if_needed(&client, &url, &dest, sha1.as_deref()).await?;
                let c = lib_done.fetch_add(1, Ordering::Relaxed) + 1;
                if c % 5 == 0 || c == total_libs {
                    let _ = app.emit(
                        "launch-progress",
                        LaunchProgress {
                            stage: "libraries".to_string(),
                            message: format!("Librerías ({c}/{total_libs})..."),
                            percent: 0.25 + (c as f32 / total_libs as f32) * 0.30,
                        },
                    );
                }
                Ok(())
            }
        })
        .buffer_unordered(10)
        .collect()
        .await;

    for r in lib_results {
        r?;
    }

    // 5. Assets
    let asset_index_id = version_json
        .pointer("/assetIndex/id")
        .and_then(|v| v.as_str())
        .unwrap_or("26");
    if let Some(asset_url) = version_json.pointer("/assetIndex/url").and_then(|v| v.as_str()) {
        let index_path = assets_dir.join("indexes").join(format!("{asset_index_id}.json"));
        let sha1 = version_json.pointer("/assetIndex/sha1").and_then(|v| v.as_str());
        download_if_needed(client, asset_url, &index_path, sha1).await?;

        let index_data: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&index_path).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;

        if let Some(objects) = index_data["objects"].as_object() {
            let mut missing_assets: Vec<(String, PathBuf, String)> = Vec::new();
            for obj in objects.values() {
                if let Some(hash) = obj["hash"].as_str() {
                    if hash.len() >= 2 {
                        let prefix = &hash[0..2];
                        let dest = assets_dir.join("objects").join(prefix).join(hash);
                        if !dest.is_file() {
                            let url = format!(
                                "https://resources.download.minecraft.net/{prefix}/{hash}"
                            );
                            missing_assets.push((url, dest, hash.to_string()));
                        }
                    }
                }
            }

            let total_assets = missing_assets.len();
            if total_assets > 0 {
                let done = Arc::new(AtomicUsize::new(0));
                emit(
                    "assets",
                    &format!("Descargando recursos de Minecraft (0/{total_assets})..."),
                    0.58,
                );
                let asset_results: Vec<Result<(), String>> = stream::iter(missing_assets)
                    .map(|(url, dest, hash)| {
                        let client = client.clone();
                        let done = done.clone();
                        let app = app.clone();
                        async move {
                            download_if_needed(&client, &url, &dest, Some(&hash)).await?;
                            let c = done.fetch_add(1, Ordering::Relaxed) + 1;
                            if c % 25 == 0 || c == total_assets {
                                let _ = app.emit(
                                    "launch-progress",
                                    LaunchProgress {
                                        stage: "assets".to_string(),
                                        message: format!("Recursos de Minecraft ({c}/{total_assets})..."),
                                        percent: 0.58 + (c as f32 / total_assets as f32) * 0.35,
                                    },
                                );
                            }
                            Ok(())
                        }
                    })
                    .buffer_unordered(16)
                    .collect()
                    .await;

                for r in asset_results {
                    r?;
                }
            }
        }
    }

    // 6. Write ephemeral launch-session.json for seamless auto-login + server-wide skin sync
    write_launch_session(&game_dir(), account)?;

    // 7. Build JVM + Game Command
    emit("launch", "Iniciando CalvosCraft...", 0.96);
    let main_class = fabric_json["mainClass"]
        .as_str()
        .unwrap_or("net.fabricmc.loader.impl.launch.knot.KnotClient");

    let cp_sep = if cfg!(target_os = "windows") { ";" } else { ":" };
    let classpath = classpath_entries
        .iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join(cp_sep);

    let mut cmd = Command::new(java_bin);
    cmd.current_dir(game_dir());
    cmd.arg(format!("-Xmx{}M", settings.ram_mb));
    cmd.arg(format!("-Xms{}M", (settings.ram_mb / 2).max(1024)));

    for extra in settings.jvm_args.split_whitespace() {
        cmd.arg(extra);
    }

    #[cfg(target_os = "macos")]
    cmd.arg("-XstartOnFirstThread");

    cmd.arg(format!("-Djava.library.path={}", natives_dir.to_string_lossy()));
    cmd.arg("-Dminecraft.launcher.brand=CalvosCraftLauncher");
    cmd.arg("-Dminecraft.launcher.version=1.0.0");
    cmd.arg(format!("-Dcalvoscraft.servidor={SERVER_HOST}"));
    cmd.arg("-cp");
    cmd.arg(&classpath);
    cmd.arg(main_class);

    let access_token = match account.kind {
        AccountKind::Microsoft => account
            .access_token
            .clone()
            .unwrap_or_else(|| "0".to_string()),
        AccountKind::CalvosCraft => "0".to_string(),
    };
    let user_type = match account.kind {
        AccountKind::Microsoft => "msa",
        AccountKind::CalvosCraft => "legacy",
    };

    cmd.args([
        "--username",
        &account.username,
        "--version",
        &format!("fabric-loader-{fabric_version}-{mc_version}"),
        "--gameDir",
        &game_dir().to_string_lossy(),
        "--assetsDir",
        &assets_dir.to_string_lossy(),
        "--assetIndex",
        asset_index_id,
        "--uuid",
        &account.uuid,
        "--accessToken",
        &access_token,
        "--userType",
        user_type,
        "--versionType",
        "CalvosCraft",
        "--width",
        &settings.width.to_string(),
        "--height",
        &settings.height.to_string(),
    ]);

    if settings.fullscreen {
        cmd.arg("--fullscreen");
    }

    if settings.auto_connect {
        cmd.arg("--quickPlayMultiplayer");
        cmd.arg(format!("{SERVER_HOST}:{SERVER_PORT}"));
    }

    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());

    let mut child = cmd.spawn().map_err(|e| {
        clear_launch_session(&game_dir());
        format!("No se pudo arrancar Java/Minecraft: {e}")
    })?;
    let pid = child.id();

    if let Some(stdout) = child.stdout.take() {
        let app_clone = app.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                let _ = app_clone.emit("game-log", line);
            }
        });
    }
    if let Some(stderr) = child.stderr.take() {
        let app_clone = app.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                let _ = app_clone.emit("game-log", format!("[ERR] {line}"));
            }
        });
    }

    // The session file never outlives the game, nor stays for the whole match
    let (running, ended) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        if ended.recv_timeout(SESSION_MAX_LIFE) == Err(mpsc::RecvTimeoutError::Timeout) {
            clear_launch_session(&game_dir());
        }
    });

    emit("running", "¡CalvosCraft iniciado!", 1.0); // Before the thread that can announce the end
    let app_wait = app.clone();
    std::thread::spawn(move || {
        let status = child.wait();
        clear_launch_session(&game_dir());
        drop(running);
        let code = status.map(|s| s.code().unwrap_or(0)).unwrap_or(-1);
        let _ = app_wait.emit("game-exit", code);
    });

    Ok(pid)
}
