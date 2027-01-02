use crate::auth::{clear_launch_session, launch_session_path, write_launch_session};
use crate::AppState;
use crate::config::{data_dir, game_dir, safe_join, Account, AccountKind, LauncherSettings, SERVER_HOST, SERVER_PORT};
use crate::game::{self, GameLock, OpenGame};
use crate::net::{download, download_all, download_if_needed, get_json, with_suffix, write_atomic, Hash, Item};
use crate::updater::REPO;
use reqwest::Client;
use serde::Serialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

/// The mod reads the launch session when the game starts loading. After this long, nobody will.
const SESSION_MAX_LIFE: Duration = Duration::from_secs(5 * 60);
/// From then until its window can be seen, and until it is clear that the graphics card can open it.
const WINDOW_TIME: Duration = Duration::from_secs(5);
/// On a slow computer the window takes longer: the launcher waits for it to put it in front.
const WINDOW_MAX_TIME: Duration = Duration::from_secs(30);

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

fn rule_applies(rule: &Value) -> bool {
    let os = &rule["os"];
    let name = os["name"].as_str().is_none_or(|name| name == current_os_name());
    let arch = os["arch"].as_str().is_none_or(|arch| arch == std::env::consts::ARCH);
    name && arch && rule.get("features").is_none()
}

fn rules_allow(rules: Option<&Vec<Value>>) -> bool {
    let Some(rules) = rules else {
        return true;
    };
    let last = rules.iter().rev().find(|rule| rule_applies(rule));
    last.is_some_and(|rule| rule["action"] == "allow")
}

/// What Minecraft and Fabric ask Java for in their own JSON.
fn jvm_arguments(json: &Value, variables: &[(&str, &str)]) -> Vec<String> {
    let entries = json.pointer("/arguments/jvm").and_then(Value::as_array);
    let mut arguments = Vec::new();
    for entry in entries.into_iter().flatten().filter(|e| rules_allow(e["rules"].as_array())) {
        let value = if entry.is_string() { entry } else { &entry["value"] };
        let texts = value.as_array().map_or(std::slice::from_ref(value), Vec::as_slice);
        for text in texts.iter().filter_map(Value::as_str) {
            arguments.push(variables.iter().fold(text.to_string(), |text, (name, value)| {
                text.replace(&format!("${{{name}}}"), value)
            }));
        }
    }
    arguments
}

/// `None` if it is not there or, in a folder of version 1.0.0, if it was left half written.
fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

/// Fabric does not say the hash of its loader in the profile, but its repository does. It is kept
/// beside the file, so that it is possible to play without connection.
async fn published_sha1(client: &Client, url: &str, dest: &Path) -> Result<Option<Hash>, String> {
    let saved = with_suffix(dest, "sha1");
    if !saved.is_file() {
        if let Err(e) = download(client, &format!("{url}.sha1"), &saved, None, &|_| {}).await {
            return if dest.is_file() { Ok(None) } else { Err(e) };
        }
    }
    let text = fs::read_to_string(&saved).map_err(|e| e.to_string())?;
    match text.split_whitespace().next().filter(|h| h.len() == 40) {
        Some(sha1) => Ok(Some(Hash::Sha1(sha1.to_string()))),
        None => {
            let _ = fs::remove_file(&saved);
            Err(format!("La huella publicada por Fabric no es válida: {url}"))
        }
    }
}

/// Where a library of Fabric goes, and from where it is downloaded.
fn fabric_library(lib: &Value) -> Option<(&str, String, String)> {
    let name = lib["name"].as_str()?;
    let rel = maven_coords_to_path(name)?;
    let base = lib["url"].as_str().unwrap_or("https://maven.fabricmc.net/");
    let url = format!("{}/{rel}", base.trim_end_matches('/'));
    Some((name, rel, url))
}

fn has_fabric(mc_root: &Path, profile: &Path) -> bool {
    let libraries = mc_root.join("libraries");
    read_json(profile).is_some_and(|json| {
        let mut libs = json["libraries"].as_array().into_iter().flatten().filter_map(fabric_library);
        libs.all(|(_, rel, _)| libraries.join(rel).is_file())
    })
}

/// The servers of Fabric are in Cloudflare, and Spanish providers block it during football matches. `modpack.yml` leaves
/// a copy in GitHub, where the modpack comes from. The hash of each library is checked later, like the others.
async fn fetch_fabric_copy(client: &Client, root: &Path, mc_version: &str, fabric_version: &str) -> Result<(), String> {
    let url = format!("https://github.com/{REPO}/releases/download/fabric-{mc_version}-{fabric_version}/fabric.zip");
    let package = root.join("fabric.zip");
    download(client, &url, &package, None, &|_| {}).await?;
    let unpacked = unpack_fabric_copy(&package, root);
    let _ = fs::remove_file(&package);
    unpacked
}

/// It has the same folders as `root`, and only the `minecraft` one is used.
fn unpack_fabric_copy(package: &Path, root: &Path) -> Result<(), String> {
    let file = fs::File::open(package).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
        if entry.is_dir() || !entry.name().starts_with("minecraft/") {
            continue;
        }
        let dest = safe_join(root, entry.name())?;
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).and_then(|_| write_atomic(&dest, &bytes, false)).map_err(|e| e.to_string())?;
    }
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

/// The mods and Java have already taken the bar up to 45 % (lib.rs), and the start begins at 96 %.
fn overall(part: f32) -> f32 {
    0.45 + part * 0.51
}

pub async fn prepare_and_launch(
    app: &AppHandle,
    client: &Client,
    java_bin: &Path,
    mc_version: &str,
    fabric_version: &str,
    account: &Account,
    settings: &LauncherSettings,
    repair: bool,
    lock: GameLock,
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

    let prepare = |stage: &str, message: &str, part: f32| emit(stage, message, overall(part));

    let mc_root = data_dir().join("minecraft");
    let libraries_dir = mc_root.join("libraries");
    let assets_dir = mc_root.join("assets");
    let versions_dir = mc_root.join("versions");
    let natives_dir = versions_dir.join(format!("{mc_version}-natives"));
    for d in ["java", "jna", "lwjgl", "netty"] {
        fs::create_dir_all(natives_dir.join(d)).map_err(|e| format!("No se ha podido preparar la carpeta del juego: {e}"))?;
    }

    // 1. Fetch Mojang Version JSON
    prepare("minecraft", &format!("Preparando Minecraft {mc_version}…"), 0.05);
    let version_json_path = versions_dir.join(format!("{mc_version}.json"));
    let version_json = match read_json(&version_json_path) {
        Some(json) => json,
        None => {
            let manifest: Value = get_json(
                client,
                "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json",
                "la lista de versiones de Minecraft",
            )
            .await?;
            let entry = manifest["versions"].as_array().and_then(|all| all.iter().find(|v| v["id"] == mc_version));
            let (Some(url), Some(sha1)) = (
                entry.and_then(|v| v["url"].as_str()),
                entry.and_then(|v| v["sha1"].as_str()),
            ) else {
                return Err(format!("Mojang no ofrece Minecraft {mc_version}."));
            };
            download(client, url, &version_json_path, Some(&Hash::Sha1(sha1.into())), &|_| {}).await?;
            read_json(&version_json_path).ok_or("Los datos de Minecraft no son válidos.")?
        }
    };

    // 2. Fetch Fabric Loader Profile JSON
    prepare("fabric", &format!("Preparando Fabric {fabric_version}…"), 0.12);
    let fabric_json_path = versions_dir.join(format!("fabric-{mc_version}-{fabric_version}.json"));
    if repair || !has_fabric(&mc_root, &fabric_json_path) {
        // If it is not there, from Fabric
        let _ = fetch_fabric_copy(client, &data_dir(), mc_version, fabric_version).await;
    }
    let fabric_json = match read_json(&fabric_json_path) {
        Some(json) => json,
        None => {
            let url = format!("https://meta.fabricmc.net/v2/versions/loader/{mc_version}/{fabric_version}/profile/json");
            download(client, &url, &fabric_json_path, None, &|_| {}).await?;
            read_json(&fabric_json_path).ok_or("Los datos de Fabric no son válidos.")?
        }
    };

    // 3. Download Client JAR
    prepare("minecraft", &format!("Descargando Minecraft {mc_version}…"), 0.18);
    let client_jar = versions_dir.join(format!("{mc_version}.jar"));
    if let Some(dl) = version_json.pointer("/downloads/client") {
        let url = dl["url"].as_str().ok_or("Los datos de Minecraft no son válidos: falta la descarga")?;
        let sha1 = dl["sha1"].as_str().ok_or("Los datos de Minecraft no son válidos: falta la huella")?;
        download_if_needed(client, url, &client_jar, &Hash::Sha1(sha1.into())).await?;
    }

    // 4. Collect Libraries (Vanilla + Fabric)
    let mut classpath_entries: Vec<PathBuf> = Vec::new();
    let mut seen_coords: HashSet<String> = HashSet::new();
    let mut lib_downloads: Vec<Item> = Vec::new();

    // Fabric libraries take precedence in classpath
    if let Some(libs) = fabric_json["libraries"].as_array() {
        for lib in libs {
            let Some((name, rel, url)) = fabric_library(lib) else { continue };
            let group_artifact = name.split(':').take(2).collect::<Vec<_>>().join(":");
            seen_coords.insert(group_artifact);
            let dest = libraries_dir.join(&rel);
            classpath_entries.push(dest.clone());
            let hash = match lib["sha1"].as_str() {
                Some(sha1) => Some(Hash::Sha1(sha1.into())),
                None => published_sha1(client, &url, &dest).await?,
            };
            if let Some(hash) = hash {
                lib_downloads.push(Item { url, dest, hash });
            }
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
                if let (Some(url), Some(path), Some(sha1)) =
                    (artifact["url"].as_str(), artifact["path"].as_str(), artifact["sha1"].as_str())
                {
                    let dest = libraries_dir.join(path);
                    if !classpath_entries.contains(&dest) {
                        classpath_entries.push(dest.clone());
                        lib_downloads.push(Item { url: url.into(), dest, hash: Hash::Sha1(sha1.into()) });
                    }
                }
            }
        }
    }
    classpath_entries.push(client_jar.clone());

    let total_libs = lib_downloads.len();
    prepare("libraries", &format!("Descargando bibliotecas (0/{total_libs})…"), 0.25);
    download_all(client, lib_downloads, 10, &|done| {
        if done % 5 == 0 || done == total_libs {
            prepare(
                "libraries",
                &format!("Descargando bibliotecas ({done}/{total_libs})…"),
                0.25 + (done as f32 / total_libs as f32) * 0.30,
            );
        }
    })
    .await?;

    // 5. Assets
    let asset_index_id = version_json
        .pointer("/assetIndex/id")
        .and_then(|v| v.as_str())
        .unwrap_or("26");
    if let Some(asset_url) = version_json.pointer("/assetIndex/url").and_then(|v| v.as_str()) {
        let index_path = assets_dir.join("indexes").join(format!("{asset_index_id}.json"));
        let sha1 = version_json
            .pointer("/assetIndex/sha1")
            .and_then(|v| v.as_str())
            .ok_or("Los recursos de Minecraft no son válidos: falta la huella")?;
        download_if_needed(client, asset_url, &index_path, &Hash::Sha1(sha1.into())).await?;
        let index = read_json(&index_path).ok_or("Los recursos de Minecraft no son válidos.")?;

        // Several names can point to the same file
        let objects = index["objects"].as_object().into_iter().flat_map(|o| o.values());
        let by_hash: HashMap<&str, Option<u64>> =
            objects.filter_map(|o| Some((o["hash"].as_str().filter(|h| h.len() == 40)?, o["size"].as_u64()))).collect();
        let mut missing: Vec<Item> = Vec::new();
        for (sha1, size) in by_hash {
            let path = format!("{}/{sha1}", &sha1[..2]);
            let dest = assets_dir.join("objects").join(&path);
            // They are half a gigabyte: the hash of all of them is only checked when repairing
            let right = !repair && fs::metadata(&dest).is_ok_and(|m| size.is_none_or(|s| s == m.len()));
            if !right {
                let url = format!("https://resources.download.minecraft.net/{path}");
                missing.push(Item { url, dest, hash: Hash::Sha1(sha1.into()) });
            }
        }
        let total_assets = missing.len();
        if total_assets > 0 {
            prepare("assets", &format!("Descargando recursos (0/{total_assets})…"), 0.58);
            download_all(client, missing, 16, &|done| {
                if done % 25 == 0 || done == total_assets {
                    prepare(
                        "assets",
                        &format!("Descargando recursos ({done}/{total_assets})…"),
                        0.58 + (done as f32 / total_assets as f32) * 0.35,
                    );
                }
            })
            .await?;
        }
    }

    // 6. Write ephemeral launch-session.json for seamless auto-login + server-wide skin sync
    write_launch_session(&game_dir(), account, settings.reopen_after_game)?;

    // 7. Build JVM + Game Command
    emit("launch", "Iniciando CalvosCraft…", 0.96);
    let main_class = fabric_json["mainClass"]
        .as_str()
        .unwrap_or("net.fabricmc.loader.impl.launch.knot.KnotClient");

    let cp_sep = if cfg!(target_os = "windows") { ";" } else { ":" };
    let classpath = classpath_entries
        .iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join(cp_sep);

    let natives = natives_dir.to_string_lossy();
    let variables = [
        ("natives_directory", &*natives),
        ("launcher_name", "CalvosCraftLauncher"),
        ("launcher_version", env!("CARGO_PKG_VERSION")),
        ("classpath", &classpath),
    ];

    #[cfg(windows)]
    crate::gpu::ask_for_the_powerful_card(java_bin);

    let mut cmd = Command::new(java_bin);
    cmd.current_dir(game_dir());
    cmd.arg(format!("-Xmx{}M", settings.ram_mb));
    cmd.arg(format!("-Xms{}M", (settings.ram_mb / 2).max(1024)));

    cmd.args(jvm_arguments(&version_json, &variables));
    cmd.args(jvm_arguments(&fabric_json, &variables));
    cmd.arg(format!("-Dcalvoscraft.servidor={SERVER_HOST}"));
    cmd.args(settings.jvm_args.split_whitespace()); // The last ones win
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

    let (out, err) = game::new_log().map_err(|e| {
        clear_launch_session(&game_dir());
        format!("No se ha podido preparar el registro del juego: {e}")
    })?;
    cmd.stdin(Stdio::null()).stdout(out).stderr(err);

    let mut child = cmd.spawn().map_err(|e| {
        clear_launch_session(&game_dir());
        format!("No se ha podido iniciar Minecraft: {e}")
    })?;
    let pid = child.id();
    let open = OpenGame::new(pid);
    open.save();

    emit("running", "CalvosCraft iniciado", 1.0); // Before the thread that can announce the end
    let app = app.clone();
    std::thread::spawn(move || {
        let ready = || {
            let message = "Todo listo.".to_string();
            let _ = app.emit("launch-progress", LaunchProgress { stage: "ready".into(), message, percent: 1.0 });
        };
        let Some(status) = wait_until_open(&mut child, ready) else {
            let reopen = app.state::<AppState>().data.lock().unwrap().settings.reopen_after_game;
            if reopen {
                open.reopen_at_the_end();
            }
            close(&app, pid);
            return;
        };
        // It has not got to open: the launcher is still here to say so
        let code = status.code().unwrap_or(-1);
        game::add_to_log(&format!("[CalvosCraft] El juego se ha cerrado (código {code})."));
        clear_launch_session(&game_dir());
        let report = game::end(&open);
        let crashed = report.is_some() || !(status.success() || open.was_closing(&game_dir()));
        crate::note_end(&app, crashed, report);
        drop(lock);
        crate::read_launch_result(&app);
        let _ = app.emit("game-exit", crashed);
    });

    Ok(pid)
}

/// Closes the launcher once the game is on screen. The window goes first, so that nothing is left behind the game
/// while the program ends, and the program ends even if something held it back.
fn close(app: &AppHandle, game: u32) {
    // Otherwise Windows chooses which window comes next, and it may not be the game
    #[cfg(windows)]
    if crate::front::is_in_front(std::process::id()) {
        crate::front::bring(game);
    }
    #[cfg(not(windows))]
    let _ = game;
    for window in app.webview_windows().values() {
        let _ = window.hide();
    }
    app.exit(0);
    std::thread::sleep(Duration::from_secs(3));
    std::process::exit(0);
}

/// `false` if the window has not appeared yet.
fn show_game(pid: u32) -> bool {
    #[cfg(windows)]
    return crate::front::bring(pid);
    #[cfg(not(windows))]
    {
        let _ = pid;
        true
    }
}

/// The mod deletes the session as it reads it, just before the window of the game appears.
/// `ready` is called then, so that the launcher can say goodbye.
/// The window of the game is put in front once, when it appears: afterwards the player decides.
/// `None` once the game is on screen, or how it ended if it did not get there.
fn wait_until_open(child: &mut Child, ready: impl Fn()) -> Option<ExitStatus> {
    let start = Instant::now();
    let mut read = None;
    let mut seen = false;
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            return Some(status);
        }
        if read.is_none() && (!launch_session_path(&game_dir()).exists() || start.elapsed() > SESSION_MAX_LIFE) {
            clear_launch_session(&game_dir());
            ready();
            read = Some(Instant::now());
        }
        seen = seen || (read.is_some() && show_game(child.id()));
        if read.is_some_and(|t| t.elapsed() > if seen { WINDOW_TIME } else { WINDOW_MAX_TIME }) {
            return None;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn preparing_minecraft_goes_on_from_java_and_ends_before_the_start() {
        let steps = [0.05, 0.12, 0.18, 0.25, 0.55, 0.58, 0.93].map(overall);
        assert!(steps[0] > 0.45 && steps[6] < 0.96 && steps.is_sorted());
    }

    #[test]
    fn jvm_arguments_follow_the_rules_and_fill_the_variables() {
        let json = json!({"arguments": {"jvm": [
            {"rules": [{"action": "allow", "os": {"name": "osx"}}], "value": ["-XstartOnFirstThread"]},
            {"rules": [{"action": "allow", "os": {"name": "windows"}}], "value": "-XX:HeapDumpPath=windows"},
            {"rules": [{"action": "allow", "os": {"arch": "x86"}}], "value": ["-Xss1M"]},
            {"rules": [{"action": "allow", "features": {"demo": true}}], "value": "-Ddemo"},
            {"rules": [{"action": "allow"}, {"action": "disallow", "os": {"name": current_os_name()}}], "value": "-Dno"},
            "-Djna.tmpdir=${natives_directory}/jna", "-DFabricMcEmu= net.minecraft.client.main.Main ", "-cp", "${classpath}"
        ]}});
        let mut expected = vec!["-Djna.tmpdir=/a b/jna", "-DFabricMcEmu= net.minecraft.client.main.Main ", "-cp", "x:y"];
        if cfg!(target_os = "macos") {
            expected.insert(0, "-XstartOnFirstThread");
        } else if cfg!(target_os = "windows") {
            expected.insert(0, "-XX:HeapDumpPath=windows");
        }
        assert_eq!(jvm_arguments(&json, &[("natives_directory", "/a b"), ("classpath", "x:y")]), expected);
    }

    #[test]
    fn the_copy_of_fabric_is_enough() {
        use std::io::Write;
        let root = std::env::temp_dir().join(format!("calvoscraft-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let (mc_root, package) = (root.join("minecraft"), root.join("fabric.zip"));
        let profile = mc_root.join("versions/fabric-26.3-0.20.1.json");
        let pack = |names: &[&str]| {
            let mut zip = zip::ZipWriter::new(fs::File::create(&package).unwrap());
            for name in names {
                zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
                zip.write_all(br#"{"libraries":[{"name":"net.fabricmc:fabric-loader:0.20.1"}]}"#).unwrap();
            }
            zip.finish().unwrap();
        };
        let jar = "minecraft/libraries/net/fabricmc/fabric-loader/0.20.1/fabric-loader-0.20.1.jar";

        pack(&["minecraft/versions/fabric-26.3-0.20.1.json", "launcher-state.json"]);
        unpack_fabric_copy(&package, &root).unwrap();
        assert!(profile.is_file() && !has_fabric(&mc_root, &profile)); // Without the library
        assert!(!root.join("launcher-state.json").exists());
        pack(&[jar]);
        unpack_fabric_copy(&package, &root).unwrap();
        assert!(has_fabric(&mc_root, &profile));
        pack(&["minecraft/../fuera.txt"]);
        assert!(unpack_fabric_copy(&package, &root).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    /// Needs internet: `cargo test -- --ignored`
    #[tokio::test]
    #[ignore]
    async fn github_has_the_copy_of_fabric() {
        let root = std::env::temp_dir().join(format!("calvoscraft-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let (mc, fabric) = (crate::config::DEFAULT_MC_VERSION, crate::config::DEFAULT_FABRIC_VERSION);
        fetch_fabric_copy(&crate::net::client(), &root, mc, fabric).await.unwrap();
        let mc_root = root.join("minecraft");
        let profile = mc_root.join(format!("versions/fabric-{mc}-{fabric}.json"));
        assert!(has_fabric(&mc_root, &profile));
        let json = read_json(&profile).unwrap();
        for lib in json["libraries"].as_array().unwrap() {
            let (_, rel, _) = fabric_library(lib).unwrap();
            let jar = mc_root.join("libraries").join(rel);
            let sha1 = lib["sha1"].as_str().map(str::to_string);
            let sha1 = sha1.unwrap_or_else(|| fs::read_to_string(with_suffix(&jar, "sha1")).unwrap());
            assert!(Hash::Sha1(sha1).matches_file(&jar), "{jar:?}");
        }
        fs::remove_dir_all(root).unwrap();
    }
}
