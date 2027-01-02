mod addons;
mod auth;
mod computer;
mod config;
mod crash;
#[cfg(windows)]
mod front;
mod game;
#[cfg(windows)]
mod gpu;
mod hosts;
mod interface;
mod java;
mod minecraft;
mod modpack;
mod net;
mod quality;
mod server_ping;
mod session;
mod skins;
mod social;
mod updater;
mod vault;
mod window;

use addons::{InstalledAddon, ModrinthSearchItem};
use auth::{DeviceCodeInfo, DevicePoll};
use config::{
    game_dir, load_state, save_state, AccountAction, AccountKind, LauncherData, LauncherSettings, PublicAccount,
    SystemInfoDto, SERVER_HOST, SERVER_PORT,
};
use game::{Found, GameLock};
use minecraft::LaunchProgress;
use modpack::ModpackStatusDto;
use reqwest::Client;
use serde::Serialize;
use server_ping::ServerStatus;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};
use updater::{LauncherUpdateInfo, Update};

const NEWS_URL: &str = "https://raw.githubusercontent.com/NkrowOne/CalvosCraft-Launcher/main/public/novedades.json";

const MAX_FRIENDS: usize = 200;

pub struct AppState {
    pub data: Mutex<LauncherData>,
    pub http: Client,
    /// The version found in GitHub: the page never chooses what is downloaded or run
    pub update: Mutex<Option<Update>>,
    /// While the game is being prepared or is open
    pub playing: Arc<AtomicBool>,
    /// The last game failed and the player has not been told yet
    pub crashed: AtomicBool,
    /// Stops the preparation of the game
    pub cancel: tokio::sync::Notify,
    /// Why, until the next time it is opened
    pub crash: Mutex<Option<crash::Crash>>,
    /// The mods are installed once at a time: «Jugar» waits for the update that began by itself
    pub mods: tokio::sync::Mutex<()>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GameState {
    pub running: bool,
    pub crashed: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AccountsSnapshot {
    pub accounts: Vec<PublicAccount>,
    pub active_account_id: Option<String>,
}

impl From<&LauncherData> for AccountsSnapshot {
    fn from(data: &LauncherData) -> Self {
        Self {
            accounts: data.accounts.iter().map(PublicAccount::from).collect(),
            active_account_id: data.active_account_id.clone(),
        }
    }
}

/// `slow_down`: the next question has to wait 5 seconds more.
#[derive(Debug, Clone, Serialize)]
pub struct MicrosoftPoll {
    pub accounts: Option<AccountsSnapshot>,
    pub slow_down: bool,
}

#[tauri::command]
fn get_system_info() -> SystemInfoDto {
    let total_mb = config::total_memory_mb();
    SystemInfoDto {
        total_ram_mb: total_mb,
        recommended_ram_mb: config::recommended_memory(total_mb),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        game_dir: game_dir().to_string_lossy().to_string(),
        launcher_version: interface::version(),
    }
}

/// From here and not from the page, which only has permission to open web addresses.
#[tauri::command]
fn open_game_folder() -> Result<(), String> {
    tauri_plugin_opener::open_path(game_dir(), None::<&str>)
        .map_err(|e| format!("No se ha podido abrir la carpeta del juego: {e}"))
}

#[tauri::command]
async fn get_server_status() -> ServerStatus {
    server_ping::ping_server(SERVER_HOST, SERVER_PORT).await
}

#[tauri::command]
fn get_friends(state: State<'_, AppState>) -> Vec<String> {
    state.data.lock().unwrap().friends.clone()
}

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
struct RecentPlayer {
    name: String,
    /// Seconds since 1970
    seen: i64,
}

fn read_recent(json: &str) -> Vec<RecentPlayer> {
    let all: Vec<RecentPlayer> = serde_json::from_str(json).unwrap_or_default();
    all.into_iter().filter(|p| server_ping::is_player_name(&p.name)).collect()
}

/// Who has been near the player. Our mod writes it while playing (Recientes.java, in Calvoscraft), and nobody else reads it.
#[tauri::command]
fn get_recent_players() -> Vec<RecentPlayer> {
    let file = game_dir().join(".calvoscraft-launcher/recent-players.json");
    read_recent(&std::fs::read_to_string(file).unwrap_or_default())
}

/// The server does not say whether a name exists, so only its form is checked.
fn with_friend(friends: &mut Vec<String>, name: &str) -> Result<(), String> {
    let name = name.trim();
    if !server_ping::is_player_name(name) {
        return Err("El nombre solo puede llevar letras sin tilde, números y guiones bajos, con 16 caracteres como máximo. Los de Bedrock empiezan por un punto.".into());
    }
    if friends.iter().any(|f| f.eq_ignore_ascii_case(name)) {
        return Err(format!("{name} ya está en tu lista."));
    }
    if friends.len() >= MAX_FRIENDS {
        return Err(format!("La lista admite {MAX_FRIENDS} amigos como máximo."));
    }
    friends.push(name.to_string());
    Ok(())
}

#[tauri::command]
fn add_friend(state: State<'_, AppState>, name: String) -> Result<Vec<String>, String> {
    let mut data = state.data.lock().unwrap();
    with_friend(&mut data.friends, &name)?;
    save_state(&data)?;
    Ok(data.friends.clone())
}

#[tauri::command]
fn remove_friend(state: State<'_, AppState>, name: String) -> Result<Vec<String>, String> {
    let mut data = state.data.lock().unwrap();
    data.friends.retain(|f| !f.eq_ignore_ascii_case(&name));
    save_state(&data)?;
    Ok(data.friends.clone())
}

/// The list of the active account, in the server. The one above is only for servers that do not have it yet.
async fn ask_friends(state: &AppState, action: social::Action, who: &str) -> Result<social::Social, String> {
    let account = {
        let mut data = state.data.lock().unwrap();
        if social::take_key(&game_dir(), &mut data.accounts) {
            save_state(&data)?;
        }
        let active = data.active_account_id.clone();
        data.accounts.iter().find(|a| Some(&a.id) == active.as_ref()).cloned()
    };
    let id = account.as_ref().map(|a| a.id.clone());
    let had = account.and_then(|a| a.friends_key);
    let mut key = had.clone();
    let answer = social::ask(SERVER_HOST, SERVER_PORT, id.clone(), &mut key, action, who).await;
    if key != had {
        let mut data = state.data.lock().unwrap();
        // Unless the game has left a new one in the meantime
        if let Some(a) = data.accounts.iter_mut().find(|a| Some(&a.id) == id.as_ref() && a.friends_key == had) {
            a.friends_key = key;
            save_state(&data)?;
        }
    }
    answer
}

#[tauri::command]
async fn get_social(state: State<'_, AppState>) -> Result<social::Social, String> {
    ask_friends(&state, social::Action::View, "").await
}

/// `who`: the identifier that the server has given or, to search and to send a request, the name.
#[tauri::command]
async fn change_social(state: State<'_, AppState>, action: social::Action, who: String) -> Result<social::Social, String> {
    ask_friends(&state, action, &who).await
}

#[tauri::command]
fn get_accounts(state: State<'_, AppState>) -> AccountsSnapshot {
    let data = state.data.lock().unwrap();
    AccountsSnapshot::from(&*data)
}

/// To log in or to register. `replaces` is the saved account that is being corrected, if any.
#[tauri::command]
async fn add_calvos_account(
    state: State<'_, AppState>,
    username: String,
    password: String,
    action: AccountAction,
    replaces: Option<String>,
) -> Result<AccountsSnapshot, String> {
    let account = auth::create_calvos_account(username, password, action)?;
    let known = auth::position_of(&state.data.lock().unwrap(), &account.username).is_some();
    if !known {
        auth::reject_official_name(&state.http, &account.username, action).await?;
    }
    let mut data = state.data.lock().unwrap();
    auth::keep_account(&mut data, account, replaces.as_deref())?;
    save_state(&data)?;
    Ok(AccountsSnapshot::from(&*data))
}

#[tauri::command]
async fn rename_calvos_account(
    state: State<'_, AppState>,
    account_id: String,
    new_username: String,
) -> Result<AccountsSnapshot, String> {
    auth::validate_username(&new_username)?;
    auth::reject_official_name(&state.http, &new_username, AccountAction::Register).await?;
    let mut data = state.data.lock().unwrap();
    let acc = data
        .accounts
        .iter_mut()
        .find(|a| a.id == account_id)
        .ok_or_else(|| "La cuenta no existe.".to_string())?;
    if acc.kind != AccountKind::CalvosCraft {
        return Err("El nombre de una cuenta de Microsoft se cambia en minecraft.net.".into());
    }
    acc.username = new_username.clone();
    acc.uuid = auth::offline_uuid(&new_username);
    acc.action = Some(AccountAction::Register); // For the server it is a new player
    acc.issue = None;
    acc.friends_key = None;
    save_state(&data)?;
    Ok(AccountsSnapshot::from(&*data))
}

#[tauri::command]
fn select_account(state: State<'_, AppState>, account_id: String) -> Result<AccountsSnapshot, String> {
    let mut data = state.data.lock().unwrap();
    if !data.accounts.iter().any(|a| a.id == account_id) {
        return Err("La cuenta no existe.".into());
    }
    data.active_account_id = Some(account_id);
    save_state(&data)?;
    Ok(AccountsSnapshot::from(&*data))
}

#[tauri::command]
fn remove_account(state: State<'_, AppState>, account_id: String) -> Result<AccountsSnapshot, String> {
    let mut data = state.data.lock().unwrap();
    data.accounts.retain(|a| a.id != account_id);
    if data.active_account_id.as_deref() == Some(&account_id) {
        data.active_account_id = data.accounts.first().map(|a| a.id.clone());
    }
    save_state(&data)?;
    Ok(AccountsSnapshot::from(&*data))
}

#[tauri::command]
async fn start_microsoft_login(state: State<'_, AppState>) -> Result<DeviceCodeInfo, String> {
    auth::start_microsoft_device_code(&state.http).await
}

#[tauri::command]
async fn poll_microsoft_login(
    state: State<'_, AppState>,
    device_code: String,
) -> Result<MicrosoftPoll, String> {
    let account = match auth::poll_microsoft_device_code(&state.http, &device_code).await? {
        DevicePoll::Pending => return Ok(MicrosoftPoll { accounts: None, slow_down: false }),
        DevicePoll::SlowDown => return Ok(MicrosoftPoll { accounts: None, slow_down: true }),
        DevicePoll::Done(account) => *account,
    };

    let mut data = state.data.lock().unwrap();
    if let Some(existing) = data.accounts.iter_mut().find(|a| a.uuid == account.uuid) {
        let id = existing.id.clone();
        existing.renew(account);
        data.active_account_id = Some(id);
    } else {
        let id = account.id.clone();
        data.accounts.push(account);
        data.active_account_id = Some(id);
    }
    save_state(&data)?;
    Ok(MicrosoftPoll { accounts: Some(AccountsSnapshot::from(&*data)), slow_down: false })
}

#[tauri::command]
fn get_skin_library(state: State<'_, AppState>) -> Vec<config::SavedSkin> {
    state.data.lock().unwrap().skin_library.clone()
}

/// Several files at once. None of them is used yet: see `equip_saved_skin`.
#[tauri::command]
fn add_skins_from_files(state: State<'_, AppState>, file_paths: Vec<String>) -> Result<skins::AddedSkins, String> {
    let mut data = state.data.lock().unwrap();
    let added = skins::add_files(&mut data.skin_library, &file_paths);
    save_state(&data)?;
    Ok(added)
}

#[tauri::command]
async fn set_skin_from_username(
    state: State<'_, AppState>,
    username: String,
    name: Option<String>,
) -> Result<(AccountsSnapshot, Vec<config::SavedSkin>), String> {
    let active_id = state
        .data
        .lock()
        .unwrap()
        .active_account_id
        .clone()
        .ok_or_else(|| "Añade una cuenta para continuar.".to_string())?;

    let skin = skins::fetch_mojang_skin(&state.http, &username).await?;
    let label = name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| username.trim().to_string());

    let mut data = state.data.lock().unwrap();
    // The same player again: the saved one is renewed instead of repeated
    let same = |s: &config::SavedSkin| match (&s.skin.mojang_nick, &skin.mojang_nick) {
        (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
        _ => false,
    };
    let previous = data.skin_library.iter().position(same).map(|i| data.skin_library.remove(i));
    let saved = config::SavedSkin {
        id: uuid::Uuid::new_v4().to_string(),
        name: previous.map_or(label, |s| s.name),
        skin: skin.clone(),
        created_at: chrono::Utc::now().timestamp(),
    };
    data.skin_library.insert(0, saved);
    if let Some(acc) = data.accounts.iter_mut().find(|a| a.id == active_id) {
        acc.skin = skin;
    }
    save_state(&data)?;
    Ok((
        AccountsSnapshot::from(&*data),
        data.skin_library.clone(),
    ))
}

/// The first time a skin from a file is used, it has to be uploaded. After that the change is immediate.
#[tauri::command]
async fn equip_saved_skin(state: State<'_, AppState>, skin_id: String) -> Result<AccountsSnapshot, String> {
    let (active_id, chosen) = {
        let data = state.data.lock().unwrap();
        let active_id = data.active_account_id.clone().ok_or_else(|| "Añade una cuenta para continuar.".to_string())?;
        let saved = data.skin_library.iter().find(|s| s.id == skin_id).ok_or_else(|| "La skin no existe.".to_string())?;
        (active_id, saved.skin.clone())
    };
    let url = if chosen.source == "custom" && chosen.url.is_none() {
        Some(skins::sign_saved(&state.http, &chosen).await?)
    } else {
        chosen.url
    };
    let mut data = state.data.lock().unwrap();
    let saved = data.skin_library.iter_mut().find(|s| s.id == skin_id).ok_or_else(|| "La skin no existe.".to_string())?;
    saved.skin.url = url;
    let skin = saved.skin.clone();
    if let Some(acc) = data.accounts.iter_mut().find(|a| a.id == active_id) {
        acc.skin = skin;
    }
    save_state(&data)?;
    Ok(AccountsSnapshot::from(&*data))
}

/// Back to the skin of the player's own account, or to none if it is not an official one.
#[tauri::command]
async fn clear_skin(state: State<'_, AppState>) -> Result<AccountsSnapshot, String> {
    let account = {
        let data = state.data.lock().unwrap();
        data.accounts.iter().find(|a| Some(&a.id) == data.active_account_id.as_ref()).cloned()
    }
    .ok_or_else(|| "Añade una cuenta para continuar.".to_string())?;
    let own = match account.kind {
        AccountKind::Microsoft => skins::fetch_mojang_skin(&state.http, &account.username).await.unwrap_or_default(),
        AccountKind::CalvosCraft => config::SkinInfo::default(),
    };
    let mut data = state.data.lock().unwrap();
    if let Some(acc) = data.accounts.iter_mut().find(|a| a.id == account.id) {
        // The address and the arms are only for the preview: with "none" the server uses the account's own
        acc.skin = config::SkinInfo { source: "none".into(), mojang_nick: None, ..own };
    }
    save_state(&data)?;
    Ok(AccountsSnapshot::from(&*data))
}

#[tauri::command]
fn rename_saved_skin(
    state: State<'_, AppState>,
    skin_id: String,
    new_name: String,
) -> Result<Vec<config::SavedSkin>, String> {
    let clean = new_name.trim();
    if clean.is_empty() || clean.chars().count() > skins::MAX_NAME {
        return Err("El nombre debe tener entre 1 y 32 caracteres.".into());
    }
    let mut data = state.data.lock().unwrap();
    let item = data
        .skin_library
        .iter_mut()
        .find(|s| s.id == skin_id)
        .ok_or_else(|| "La skin no existe.".to_string())?;
    item.name = clean.to_string();
    save_state(&data)?;
    Ok(data.skin_library.clone())
}

#[tauri::command]
fn delete_saved_skin(
    state: State<'_, AppState>,
    skin_id: String,
) -> Result<Vec<config::SavedSkin>, String> {
    let mut data = state.data.lock().unwrap();
    if let Some(pos) = data.skin_library.iter().position(|s| s.id == skin_id) {
        let removed = data.skin_library.remove(pos);
        if let Some(local) = removed.skin.local_file {
            let _ = std::fs::remove_file(local);
        }
    }
    save_state(&data)?;
    Ok(data.skin_library.clone())
}

#[tauri::command]
fn set_skin_variant(state: State<'_, AppState>, variant: String) -> Result<AccountsSnapshot, String> {
    let mut data = state.data.lock().unwrap();
    let active_id = data
        .active_account_id
        .clone()
        .ok_or_else(|| "Añade una cuenta para continuar.".to_string())?;
    let norm = if variant == "slim" {
        "slim".to_string()
    } else {
        "classic".to_string()
    };
    let mut match_url: Option<String> = None;
    let mut match_local: Option<String> = None;
    if let Some(acc) = data.accounts.iter_mut().find(|a| a.id == active_id) {
        acc.skin.variant = norm.clone();
        match_url = acc.skin.url.clone();
        match_local = acc.skin.local_file.clone();
    }
    for saved in &mut data.skin_library {
        if (match_url.is_some() && saved.skin.url == match_url)
            || (match_local.is_some() && saved.skin.local_file == match_local)
        {
            saved.skin.variant = norm.clone();
        }
    }
    save_state(&data)?;
    Ok(AccountsSnapshot::from(&*data))
}

#[tauri::command]
fn get_local_skin_preview(path: String) -> Result<String, String> {
    skins::read_local_skin_data_url(&path)
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> LauncherSettings {
    state.data.lock().unwrap().settings.clone()
}

#[tauri::command]
fn save_settings(state: State<'_, AppState>, settings: LauncherSettings) -> Result<(), String> {
    let mut data = state.data.lock().unwrap();
    data.settings = settings;
    save_state(&data)
}

#[tauri::command]
async fn check_modpack(state: State<'_, AppState>) -> Result<ModpackStatusDto, String> {
    let snapshot = state.data.lock().unwrap().clone();
    Ok(modpack::check_modpack_status(&state.http, &snapshot).await)
}

/// When the game closes or the launcher opens: what is new is installed without waiting for «Jugar».
#[tauri::command]
async fn update_modpack(app: AppHandle, state: State<'_, AppState>) -> Result<ModpackStatusDto, String> {
    if state.playing.load(Ordering::SeqCst) {
        return Err("El juego está abierto.".into()); // Windows does not let change a mod that is in use
    }
    sync_mods(&state, false, move |message, percent| {
        let _ = app.emit("modpack-progress", LaunchProgress { stage: "modpack".into(), message: message.into(), percent });
    })
    .await?;
    check_modpack(state).await
}

/// Reads what is installed when its turn comes: what another one has just installed is not installed again.
async fn sync_mods<F: Fn(&str, f32) + Sync>(state: &AppState, force: bool, on_progress: F) -> Result<(String, String), String> {
    let _turn = state.mods.lock().await;
    let mut installed = state.data.lock().unwrap().clone();
    let versions = modpack::sync_modpack(&state.http, &mut installed, force, on_progress).await?;
    let mut data = state.data.lock().unwrap();
    data.installed_modpack_version = installed.installed_modpack_version;
    data.installed_modpack_sha512 = installed.installed_modpack_sha512;
    data.installed_minecraft = installed.installed_minecraft;
    data.installed_fabric = installed.installed_fabric;
    data.managed_modpack_files = installed.managed_modpack_files;
    let _ = save_state(&data);
    Ok(versions)
}

#[tauri::command]
fn take_reopen() -> bool {
    auth::take_reopen(&game_dir())
}

#[tauri::command]
fn list_addons(state: State<'_, AppState>, kind: String) -> Result<Vec<InstalledAddon>, String> {
    let data = state.data.lock().unwrap();
    addons::list_installed_addons(&kind, &data)
}

/// The game writes its options when it closes, and Windows does not let it lose a mod that it is using.
fn game_closed(state: &AppState) -> Result<(), String> {
    if state.playing.load(Ordering::SeqCst) {
        return Err("Cierra el juego para cambiar los extras.".into());
    }
    Ok(())
}

/// What is installed, as Modrinth calls it: the names of the files do not always look like the ones of the catalogue.
#[tauri::command]
async fn get_installed_projects(state: State<'_, AppState>, kind: String) -> Result<Vec<String>, String> {
    Ok(addons::installed_projects(&state.http, &kind).await?.into_keys().collect())
}

#[tauri::command]
fn import_addon(state: State<'_, AppState>, kind: String, path: String) -> Result<InstalledAddon, String> {
    game_closed(&state)?;
    addons::import_local_addon(&kind, &path)
}

#[tauri::command]
fn delete_addon(
    state: State<'_, AppState>,
    kind: String,
    filename: String,
) -> Result<(), String> {
    game_closed(&state)?;
    let data = state.data.lock().unwrap();
    addons::delete_addon(&kind, &filename, &data)
}

#[tauri::command]
fn set_addon_active(state: State<'_, AppState>, kind: String, filename: String, active: bool) -> Result<(), String> {
    game_closed(&state)?;
    let data = state.data.lock().unwrap();
    addons::set_addon_active(&kind, &filename, active, &data)
}

#[tauri::command]
fn activate_shader(state: State<'_, AppState>, filename: Option<String>) -> Result<(), String> {
    game_closed(&state)?;
    addons::set_active_shader(filename.as_deref())
}

#[tauri::command]
async fn search_modrinth(
    state: State<'_, AppState>,
    kind: String,
    query: String,
) -> Result<Vec<ModrinthSearchItem>, String> {
    addons::search_modrinth(&state.http, &kind, &query).await
}

#[tauri::command]
async fn get_addon_page(state: State<'_, AppState>, project_id: String) -> Result<addons::AddonPage, String> {
    addons::addon_page(&state.http, &project_id).await
}

#[tauri::command]
async fn get_installed_addon_page(state: State<'_, AppState>, kind: String, filename: String) -> Result<addons::AddonPage, String> {
    addons::installed_addon_page(&state.http, &kind, &filename).await
}

#[tauri::command]
async fn install_modrinth(
    state: State<'_, AppState>,
    kind: String,
    project_id: String,
) -> Result<Vec<InstalledAddon>, String> {
    game_closed(&state)?;
    let snapshot = state.data.lock().unwrap().clone();
    addons::install_modrinth_project(&state.http, &kind, &project_id, &snapshot).await
}

/// `None` if the player has cancelled it.
#[tauri::command]
async fn launch_game(app: AppHandle, state: State<'_, AppState>, force_modpack_repair: bool) -> Result<Option<u32>, String> {
    // It can only stop while it waits for a download: each file is complete or is not there, and the game is not open yet
    tokio::select! {
        result = prepare_game(app, &state, force_modpack_repair) => result.map(Some),
        _ = state.cancel.notified() => Ok(None),
    }
}

#[tauri::command]
fn cancel_launch(state: State<'_, AppState>) {
    state.cancel.notify_waiters();
}

async fn prepare_game(app: AppHandle, state: &AppState, force_modpack_repair: bool) -> Result<u32, String> {
    let lock = GameLock::take(&state.playing)?;
    *state.crash.lock().unwrap() = None;
    let (mut account, settings) = {
        let data = state.data.lock().unwrap();
        let active_id = data
            .active_account_id
            .clone()
            .ok_or_else(|| "Añade una cuenta para jugar.".to_string())?;
        let acc = data
            .accounts
            .iter()
            .find(|a| a.id == active_id)
            .cloned()
            .ok_or_else(|| "La cuenta no existe.".to_string())?;
        (acc, data.settings.clone())
    };

    // 0. With the servers diverted neither the session nor the game work
    if let Some(issue) = hosts::blocking_for(account.kind == AccountKind::Microsoft) {
        let _ = app.emit("hosts-issue", &issue);
        return Err(hosts::block_message(&issue));
    }

    // 1. Make sure that the server is going to accept the Microsoft session
    if account.kind == AccountKind::Microsoft {
        let _ = app.emit(
            "launch-progress",
            LaunchProgress {
                stage: "auth".into(),
                message: "Comprobando la cuenta de Microsoft…".into(),
                percent: 0.03,
            },
        );
        let fresh = auth::ensure_microsoft_session(&state.http, &account).await?;
        account.renew(fresh.clone());
        let mut data = state.data.lock().unwrap();
        if let Some(a) = data.accounts.iter_mut().find(|a| a.id == account.id) {
            a.renew(fresh);
        }
        let _ = save_state(&data);
    }

    // 2. Auto-update / verify Modpack
    let app_mp = app.clone();
    let (mc_ver, fabric_ver) = sync_mods(state, force_modpack_repair, move |msg, pct| {
        let _ = app_mp.emit(
            "launch-progress",
            LaunchProgress {
                stage: "modpack".into(),
                message: msg.to_string(),
                percent: pct * 0.30,
            },
        );
    })
    .await?;
    let data_copy = state.data.lock().unwrap().clone();

    // The first time, the graphics that suit the computer. If they cannot be set, the game starts with its usual options
    if let Some(level) = quality::to_start(&data_copy, this_computer(&app)) {
        let _ = app.emit(
            "launch-progress",
            LaunchProgress {
                stage: "modpack".into(),
                message: "Preparando la calidad gráfica…".into(),
                percent: 0.30,
            },
        );
        if quality::start(&state.http, level, &data_copy).await.is_ok() {
            let mut data = state.data.lock().unwrap();
            data.quality_by_launcher = data.quality.is_none();
            data.quality = Some(level);
            let _ = save_state(&data);
        }
    }
    quality::tell_game(&data_copy);

    // 3. Ensure Java 25 JRE
    let app_java = app.clone();
    let java_bin = java::ensure_java_25(
        &state.http,
        settings.java_path_override.as_deref(),
        move |msg, pct| {
            let _ = app_java.emit(
                "launch-progress",
                LaunchProgress {
                    stage: "java".into(),
                    message: msg.to_string(),
                    percent: 0.30 + pct * 0.15,
                },
            );
        },
    )
    .await?;

    // 4. Download/Verify Minecraft 26.3 + Fabric + Launch!
    minecraft::prepare_and_launch(
        &app,
        &state.http,
        &java_bin,
        &mc_ver,
        &fabric_ver,
        &account,
        &settings,
        force_modpack_repair,
        lock,
    )
    .await
}

#[tauri::command]
fn get_game_state(state: State<'_, AppState>) -> GameState {
    GameState {
        running: state.playing.load(Ordering::SeqCst),
        crashed: state.crashed.swap(false, Ordering::SeqCst),
    }
}

#[tauri::command]
fn get_crash(state: State<'_, AppState>) -> Option<crash::Crash> {
    state.crash.lock().unwrap().clone()
}

#[tauri::command]
fn check_hosts() -> Option<hosts::HostsIssue> {
    hosts::check()
}

#[tauri::command]
async fn repair_hosts() -> Result<Option<hosts::HostsIssue>, String> {
    tokio::task::spawn_blocking(hosts::repair)
        .await
        .map_err(|e| format!("No se ha podido corregir el archivo hosts: {e}"))?
}

/// The first time it asks the graphics cards: not from the thread of the window.
fn this_computer(app: &AppHandle) -> computer::Computer {
    computer::this(window::screen_pixels(app))
}

#[tauri::command]
async fn get_quality(app: AppHandle, state: State<'_, AppState>) -> Result<quality::Quality, String> {
    let data = state.data.lock().unwrap().clone();
    tokio::task::spawn_blocking(move || quality::current(&data, this_computer(&app))).await.map_err(|e| e.to_string())
}

/// The game writes its options when it closes: with it open, the change would be lost.
#[tauri::command]
async fn set_quality(app: AppHandle, state: State<'_, AppState>, level: quality::Level) -> Result<quality::Quality, String> {
    let _lock = GameLock::take(&state.playing).map_err(|_| "Cierra el juego para cambiar la calidad.".to_string())?;
    let data = state.data.lock().unwrap().clone();
    quality::choose(&state.http, level, &data).await?;
    let computer = this_computer(&app);
    let mut data = state.data.lock().unwrap();
    data.quality = Some(level);
    data.quality_by_launcher = false;
    data.quality_advice_read = true;
    save_state(&data)?;
    Ok(quality::current(&data, computer))
}

#[tauri::command]
fn close_quality_advice(state: State<'_, AppState>) -> Result<(), String> {
    let mut data = state.data.lock().unwrap();
    data.quality_advice_read = true;
    save_state(&data)
}

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
struct News {
    date: String,
    title: String,
    text: String,
    link: Option<String>,
    /// The image and the sections: only the page understands them, and it can be newer than the program
    #[serde(flatten)]
    rest: serde_json::Map<String, serde_json::Value>,
}

/// The news are read from the repository, so that they can change without a new version of the launcher.
#[tauri::command]
async fn get_news(state: State<'_, AppState>) -> Result<Vec<News>, String> {
    net::get_json(&state.http, NEWS_URL, "las novedades").await
}

#[tauri::command]
fn get_game_log() -> Vec<String> {
    game::read_log()
}

/// The launcher may be opened during a match, or after one that ended without it.
fn find_game(app: &AppHandle) {
    let state = app.state::<AppState>();
    match game::find() {
        Found::Nothing => {}
        Found::Ended(report) => {
            state.crashed.store(report.is_some(), Ordering::SeqCst);
            note_end(app, report.is_some(), report);
        }
        Found::Running(open) => {
            let Ok(lock) = GameLock::take(&state.playing) else {
                return;
            };
            let app = app.clone();
            std::thread::spawn(move || {
                open.wait();
                let report = game::end(&open);
                let crashed = report.is_some();
                note_end(&app, crashed, report);
                drop(lock);
                read_launch_result(&app);
                let _ = app.emit("game-exit", crashed);
            });
            return;
        }
    }
    auth::clear_launch_session(&game_dir()); // In case the computer went off while the game was starting
}

/// Before announcing the end, so that the window finds the explanation.
pub(crate) fn note_end(app: &AppHandle, crashed: bool, report: Option<PathBuf>) {
    let state = app.state::<AppState>();
    let data = state.data.lock().unwrap().clone();
    *state.crash.lock().unwrap() = crashed.then(|| crash::explain(report.as_deref(), &data));
}

/// When the game closes, or at the start if the launcher was closed before it.
pub(crate) fn read_launch_result(app: &AppHandle) {
    let state = app.state::<AppState>();
    let mut data = state.data.lock().unwrap();
    if auth::note_rejection(&game_dir(), &mut data) {
        let _ = save_state(&data);
        let _ = app.emit("accounts-changed", AccountsSnapshot::from(&*data));
    }
}

#[tauri::command]
async fn check_launcher_update(state: State<'_, AppState>) -> Result<LauncherUpdateInfo, String> {
    let (info, update) = updater::check_for_update(&state.http).await?;
    *state.update.lock().unwrap() = update;
    Ok(info)
}

fn found_update(state: &AppState) -> Result<Update, String> {
    state
        .update
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "No hay ninguna actualización del launcher.".to_string())
}

#[tauri::command]
async fn download_launcher_update(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    updater::download_update(&app, &state.http, &found_update(&state)?).await
}

/// While it is being installed the window does not close: halfway there would be no program to open.
static INSTALLING: AtomicBool = AtomicBool::new(false);

#[tauri::command]
async fn apply_launcher_update(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let update = updater::latest(&app, &state.http, found_update(&state)?).await;
    if update.inside {
        return interface::apply(&app, &update.version);
    }
    if INSTALLING.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    let main = window::main_window(&app);
    let place = main.as_ref().and_then(window::place);
    // The new window opens behind this one, which goes away when the other is drawn
    let on_top = |yes| main.as_ref().map(|w| w.set_always_on_top(yes));
    on_top(true);
    let result = tauri::async_runtime::spawn_blocking(move || updater::apply_update_and_restart(&app, &update, place))
        .await
        .unwrap_or_else(|e| Err(format!("No se ha podido instalar la actualización: {e}")));
    on_top(false);
    INSTALLING.store(false, Ordering::SeqCst);
    result
}

#[tauri::command]
fn page_ready(app: AppHandle) {
    window::reveal(&app);
}

#[tauri::command]
fn page_drawn(app: AppHandle) {
    interface::confirm();
    window::drawn(&app);
}

/// The page has stopped because of an error of its own. False if there is no other to go back to.
#[tauri::command]
fn page_failed(app: AppHandle) -> bool {
    interface::reject(&app)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    if hosts::repair_if_asked() || !game::wait_if_asked() {
        return;
    }
    let initial_data = load_state();
    let updating = updater::note_started();
    let mut context = tauri::generate_context!();
    interface::serve(&mut context);

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState {
            data: Mutex::new(initial_data),
            http: net::client(),
            update: Mutex::new(None),
            playing: Arc::new(AtomicBool::new(false)),
            crashed: AtomicBool::new(false),
            cancel: tokio::sync::Notify::new(),
            crash: Mutex::new(None),
            mods: tokio::sync::Mutex::new(()),
        })
        .setup(move |app| {
            window::prepare(app.handle(), updating);
            find_game(app.handle());
            read_launch_result(app.handle());
            std::thread::spawn(updater::remove_leftovers);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_system_info,
            open_game_folder,
            get_server_status,
            get_friends,
            get_recent_players,
            add_friend,
            remove_friend,
            get_social,
            change_social,
            get_accounts,
            add_calvos_account,
            rename_calvos_account,
            select_account,
            remove_account,
            start_microsoft_login,
            poll_microsoft_login,
            get_skin_library,
            add_skins_from_files,
            set_skin_from_username,
            equip_saved_skin,
            clear_skin,
            rename_saved_skin,
            delete_saved_skin,
            set_skin_variant,
            get_local_skin_preview,
            get_settings,
            save_settings,
            check_modpack,
            update_modpack,
            take_reopen,
            list_addons,
            get_installed_projects,
            import_addon,
            delete_addon,
            set_addon_active,
            activate_shader,
            search_modrinth,
            get_addon_page,
            get_installed_addon_page,
            install_modrinth,
            launch_game,
            cancel_launch,
            get_game_state,
            get_game_log,
            get_crash,
            check_hosts,
            repair_hosts,
            get_quality,
            set_quality,
            close_quality_advice,
            get_news,
            check_launcher_update,
            download_launcher_update,
            apply_launcher_update,
            page_ready,
            page_drawn,
            page_failed,
        ])
        .on_page_load(|webview, load| {
            if load.event() == tauri::webview::PageLoadEvent::Finished {
                interface::watch(webview.app_handle());
            }
        })
        .on_window_event(|_, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if INSTALLING.load(Ordering::SeqCst) {
                    api.prevent_close();
                }
            }
        })
        .run(context)
        .expect("Error iniciando CalvosCraft Launcher");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_news_reach_the_page_whole() {
        let file: serde_json::Value = serde_json::from_str(include_str!("../../public/novedades.json")).unwrap();
        let news: Vec<News> = serde_json::from_value(file.clone()).unwrap();
        assert!(!news.is_empty());
        assert_eq!(serde_json::to_value(news).unwrap(), file);
    }

    #[test]
    fn recent_players_come_from_the_file_of_the_mod() {
        let found = read_recent(r#"[{"name":"CalvoPro","seen":1798596000},{"name":"§cNo vale","seen":1}]"#);
        assert_eq!(found.iter().map(|p| (p.name.as_str(), p.seen)).collect::<Vec<_>>(), [("CalvoPro", 1798596000)]);
        assert!(read_recent("").is_empty() && read_recent("[{").is_empty());
    }

    #[test]
    fn a_friend_is_only_once_in_the_list() {
        let mut friends = Vec::new();
        with_friend(&mut friends, " CalvoPro ").unwrap();
        assert!(with_friend(&mut friends, "calvopro").is_err());
        assert!(with_friend(&mut friends, "José").is_err());
        with_friend(&mut friends, ".Movil_1").unwrap();
        assert_eq!(friends, ["CalvoPro", ".Movil_1"]);
    }
}
