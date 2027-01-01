//! Three levels of graphics instead of twenty options. They are written where the game keeps its own.

use crate::addons::{get_active_shader, install_modrinth_project, list_installed_addons, set_active_shader};
use crate::computer::{Computer, Modest};
use crate::config::{game_dir, LauncherData};
use crate::net::write_atomic;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

/// BSL, chosen by the owner. It is downloaded from Modrinth because its licence does not allow to include it.
const SHADER: &str = "Q1vvjJYV";

/// Its files are called "BSL_v10.1.10.zip".
fn is_bsl(filename: &str) -> bool {
    filename.to_lowercase().starts_with("bsl_v")
}

const KEYS: [&str; 9] = [
    "renderDistance",
    "simulationDistance",
    "entityDistanceScaling",
    "particles",
    "renderClouds",
    "entityShadows",
    "biomeBlendRadius",
    "cutoutLeaves",
    "weatherRadius",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Fast,
    Balanced,
    High,
}

impl Level {
    fn values(self) -> [&'static str; 9] {
        match self {
            Level::Fast => ["8", "5", "0.75", "1", "\"false\"", "false", "0", "false", "5"],
            Level::Balanced => ["12", "8", "1.0", "0", "\"true\"", "true", "2", "true", "10"],
            Level::High => ["16", "10", "1.25", "0", "\"true\"", "true", "5", "true", "10"],
        }
    }

    /// In the file shared with the game
    fn name(self) -> &'static str {
        match self {
            Level::Fast => "fast",
            Level::Balanced => "balanced",
            Level::High => "high",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Advice {
    /// The game has never been opened: it will start with the one that suits the computer
    Start,
    /// It was started with it
    Set,
    /// Whoever was already playing on a modest computer keeps their options, and is only told about `Fast`
    Try,
}

#[derive(Debug, Clone, Serialize)]
pub struct Quality {
    /// The game creates its options the first time it is opened, with the ones of CalvosCraft. Before that, the level
    /// chosen is saved, and it is applied then
    pub available: bool,
    /// None if no level has ever been chosen and the options are not those of any
    pub level: Option<Level>,
    /// The player has changed some of its options since then, in the game or in Extras
    pub changed: bool,
    /// Why this computer goes better with `Fast`
    pub modest: Option<Modest>,
    /// The one that suits this computer, if it is not the usual one
    pub recommended: Option<Level>,
    pub advice: Option<Advice>,
}

fn options_file() -> PathBuf {
    game_dir().join("options.txt")
}

/// The last level chosen, here or in the game. Its menu (`GraficosDeLosMods.java`) reads and writes it too, to show the same one.
fn chosen_file() -> PathBuf {
    game_dir().join("config/calvoscraft-calidad.txt")
}

fn read_chosen() -> Option<Level> {
    let name = fs::read_to_string(chosen_file()).ok()?;
    [Level::Fast, Level::Balanced, Level::High].into_iter().find(|l| l.name() == name.trim())
}

/// Without it, the game shows the level most like its options.
fn write_chosen(level: Level) {
    let _ = write_atomic(&chosen_file(), format!("{}\n", level.name()).as_bytes(), false);
}

/// For whoever chose it with a version that did not write it there.
pub fn tell_game(data: &LauncherData) {
    if let Some(level) = data.quality.filter(|_| !chosen_file().exists()) {
        write_chosen(level);
    }
}

/// Changes the lines of the level, or adds them, and leaves the rest as they are.
fn apply(options: &str, level: Level) -> String {
    let mut lines: Vec<String> = options.lines().map(Into::into).collect();
    let changes = KEYS.into_iter().zip(level.values()).chain([("graphicsPreset", "\"custom\"")]);
    for (key, value) in changes {
        let line = format!("{key}:{value}");
        match lines.iter_mut().find(|l| l.split_once(':').is_some_and(|(k, _)| k == key)) {
            Some(old) => *old = line,
            None => lines.push(line),
        }
    }
    lines.join("\n") + "\n"
}

fn level_of(options: &str, shader: Option<&str>) -> Option<Level> {
    let value = |key: &str| options.lines().find_map(|l| l.split_once(':').filter(|(k, _)| *k == key).map(|(_, v)| v));
    let same = |level: &Level| KEYS.iter().zip(level.values()).all(|(k, v)| value(k) == Some(v));
    [Level::Fast, Level::Balanced, Level::High].into_iter().find(|l| {
        same(l)
            && match l {
                Level::High => shader.is_some_and(is_bsl),
                _ => shader.is_none(),
            }
    })
}

/// The options of CalvosCraft: the game copies them if there are none.
fn default_options_file() -> PathBuf {
    game_dir().join("configureddefaults").join("options.txt")
}

fn recommended(computer: Computer) -> Option<Level> {
    match computer.modest {
        Some(_) => Some(Level::Fast),
        None => computer.powerful.then_some(Level::High),
    }
}

/// What the options say comes first. If they are of no level, the last one chosen is still remembered.
fn quality_of(options: Option<&str>, shader: Option<&str>, data: &LauncherData, computer: Computer) -> Quality {
    let exact = options.and_then(|o| level_of(o, shader));
    let saved = data.quality;
    let recommended = recommended(computer);
    let far = |o: &str| {
        let distance = o.lines().find_map(|l| l.strip_prefix("renderDistance:")).and_then(|d| d.trim().parse::<u32>().ok());
        distance.is_some_and(|d| d > 8) || shader.is_some()
    };
    let advice = match options {
        _ if recommended.is_none() || data.quality_advice_read => None,
        None => (saved.is_none() && first_level(data, computer, shader).is_some()).then_some(Advice::Start),
        Some(_) if data.quality_by_launcher => (exact == recommended).then_some(Advice::Set),
        Some(o) => (computer.modest.is_some() && saved.is_none() && far(o)).then_some(Advice::Try),
    };
    let first = options.is_none().then(|| first_level(data, computer, shader).unwrap_or(Level::Balanced));
    Quality {
        available: options.is_some(),
        level: exact.or(saved).or(first),
        changed: options.is_some() && exact.is_none() && saved.is_some(),
        modest: computer.modest,
        recommended,
        advice,
    }
}

pub fn current(data: &LauncherData, computer: Computer) -> Quality {
    let quality = quality_of(fs::read_to_string(options_file()).ok().as_deref(), get_active_shader().as_deref(), data, computer);
    match read_chosen() {
        // The options are of no level: the one chosen in the game may be later than the one chosen here
        Some(level) if quality.changed || quality.level.is_none() => Quality { level: Some(level), changed: true, ..quality },
        _ => quality,
    }
}

/// What the player has chosen or, without that, the one that suits the computer. None: the usual options.
/// Whoever has already put other shaders in Extras keeps them.
fn first_level(data: &LauncherData, computer: Computer, shader: Option<&str>) -> Option<Level> {
    data.quality.or(recommended(computer).filter(|l| *l != Level::High || shader.is_none_or(is_bsl)))
}

/// The level to set before the game is opened for the first time. If there are options, they are of the player
/// and nothing is touched.
pub fn to_start(data: &LauncherData, computer: Computer) -> Option<Level> {
    if options_file().exists() {
        return None;
    }
    first_level(data, computer, get_active_shader().as_deref())
}

/// The options of CalvosCraft, with the level already set. First what may fail: without its shaders, the high one
/// is not left halfway.
pub async fn start(client: &Client, level: Level, state: &LauncherData) -> Result<(), String> {
    let options = fs::read_to_string(default_options_file()).map_err(|e| e.to_string())?;
    if level == Level::High {
        use_bsl(client, state).await?;
    }
    write_atomic(&options_file(), apply(&options, level).as_bytes(), false).map_err(|e| e.to_string())?;
    write_chosen(level);
    Ok(())
}

/// Any other shader stays installed, to be able to go back to it in Extras.
async fn use_bsl(client: &Client, state: &LauncherData) -> Result<(), String> {
    if get_active_shader().as_deref().is_some_and(is_bsl) {
        return Ok(());
    }
    match list_installed_addons("shader", state)?.iter().find(|s| is_bsl(&s.filename)) {
        Some(bsl) => set_active_shader(Some(&bsl.filename)),
        None => install_modrinth_project(client, "shader", SHADER, state).await.map(|_| ()),
    }
}

pub async fn choose(client: &Client, level: Level, state: &LauncherData) -> Result<(), String> {
    let Ok(options) = fs::read_to_string(options_file()) else {
        // It is saved and applied when the game is opened for the first time
        return Ok(());
    };
    // First what may fail: without a connection there is no shader to download
    if level == Level::High {
        use_bsl(client, state).await?;
    } else {
        set_active_shader(None)?;
    }
    write_atomic(&options_file(), apply(&options, level).as_bytes(), false)
        .map_err(|e| format!("No se ha podido guardar la calidad: {e}"))?;
    write_chosen(level);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_level_only_changes_its_own_options() {
        let before = "version:5023\nlang:es_es\nrenderDistance:4\nkey_key.voice_chat:key.keyboard.v\n";
        for level in [Level::Fast, Level::Balanced, Level::High] {
            let after = apply(before, level);
            assert!(after.starts_with("version:5023\nlang:es_es\nrenderDistance:"));
            assert!(after.contains("key_key.voice_chat:key.keyboard.v\n"));
            assert_eq!(after.matches("renderDistance").count(), 1);
            let (own, other) = if level == Level::High { (Some("BSL_v10.1.10.zip"), None) } else { (None, Some("BSL_v10.1.10.zip")) };
            assert_eq!(level_of(&after, own), Some(level));
            assert_eq!(level_of(&after, other), None);
            assert_eq!(level_of(&after, Some("ComplementaryReimagined_r5.6.zip")), None);
            assert_eq!(apply(&after, level), after);
        }
        assert_eq!(level_of(before, None), None);
    }

    #[test]
    fn the_chosen_level_is_remembered() {
        let shown = |options: Option<&str>, shader, saved| {
            let data = LauncherData { quality: saved, ..Default::default() };
            let quality = quality_of(options, shader, &data, Computer::default());
            (quality.available, quality.level, quality.changed)
        };
        let balanced = apply("", Level::Balanced);
        let touched = balanced.replace("renderDistance:12", "renderDistance:14");
        assert_eq!(shown(Some(&balanced), None, Some(Level::Balanced)), (true, Some(Level::Balanced), false));
        assert_eq!(shown(Some(&touched), None, Some(Level::Balanced)), (true, Some(Level::Balanced), true));
        assert_eq!(shown(Some(&balanced), Some("Otro.zip"), Some(Level::Balanced)), (true, Some(Level::Balanced), true));
        // Chosen with a version that did not save it, or the options of another level set by hand
        assert_eq!(shown(Some(&balanced), None, None), (true, Some(Level::Balanced), false));
        assert_eq!(shown(Some(&balanced), None, Some(Level::High)), (true, Some(Level::Balanced), false));
        assert_eq!(shown(Some(&touched), None, None), (true, None, false));
        assert_eq!(shown(None, None, None), (false, Some(Level::Balanced), false));
    }

    #[test]
    fn a_modest_computer_starts_fast_and_whoever_already_plays_is_only_told() {
        let (computer, other) = (Computer { modest: Some(Modest::Memory), powerful: false }, Computer::default());
        let advice = |options: Option<&str>, data: &LauncherData, computer| {
            let quality = quality_of(options, None, data, computer);
            (quality.level, quality.advice)
        };
        let (usual, fast) = (apply("", Level::Balanced), apply("", Level::Fast));
        let new = LauncherData::default();
        assert_eq!(advice(None, &new, computer), (Some(Level::Fast), Some(Advice::Start)));
        assert_eq!(advice(None, &new, other), (Some(Level::Balanced), None));
        // Already playing
        assert_eq!(advice(Some(&usual), &new, computer), (Some(Level::Balanced), Some(Advice::Try)));
        assert_eq!(advice(Some(&usual), &new, other), (Some(Level::Balanced), None));
        assert_eq!(advice(Some("renderDistance:6\n"), &new, computer), (None, None));
        // Set by the launcher, and then changed in the game
        let set = LauncherData { quality: Some(Level::Fast), quality_by_launcher: true, ..Default::default() };
        assert_eq!(advice(Some(&fast), &set, computer), (Some(Level::Fast), Some(Advice::Set)));
        assert_eq!(advice(Some(&usual), &set, computer), (Some(Level::Balanced), None));
        // Whoever has chosen, or has read it, is not told again
        let chosen = LauncherData { quality: Some(Level::Balanced), ..Default::default() };
        let read = LauncherData { quality_advice_read: true, ..Default::default() };
        assert_eq!(advice(None, &chosen, computer), (Some(Level::Balanced), None));
        assert_eq!(advice(Some(&usual), &chosen, computer), (Some(Level::Balanced), None));
        assert_eq!(advice(Some(&usual), &read, computer), (Some(Level::Balanced), None));
        assert_eq!(first_level(&read, computer, None), Some(Level::Fast));
        assert_eq!(first_level(&chosen, computer, None), Some(Level::Balanced));
        assert_eq!(first_level(&new, other, None), None);
    }

    #[test]
    fn a_powerful_computer_starts_high_and_whoever_already_plays_notices_nothing() {
        let computer = Computer { modest: None, powerful: true };
        let (bsl, other) = (Some("BSL_v10.1.10.zip"), Some("ComplementaryReimagined_r5.6.zip"));
        let shown = |options: Option<&str>, shader, data: &LauncherData| {
            let quality = quality_of(options, shader, data, computer);
            assert_eq!(quality.recommended, Some(Level::High));
            (quality.level, quality.advice)
        };
        let (usual, high) = (apply("", Level::Balanced), apply("", Level::High));
        let new = LauncherData::default();
        assert_eq!(shown(None, None, &new), (Some(Level::High), Some(Advice::Start)));
        assert_eq!(first_level(&new, computer, None), Some(Level::High));
        // Already playing, with the usual options or with their own
        assert_eq!(shown(Some(&usual), None, &new), (Some(Level::Balanced), None));
        assert_eq!(shown(Some("renderDistance:20\n"), other, &new), (None, None));
        // Other shaders put in Extras before playing
        assert_eq!(shown(None, other, &new), (Some(Level::Balanced), None));
        assert_eq!(first_level(&new, computer, other), None);
        // Another one chosen before playing
        let chosen = LauncherData { quality: Some(Level::Balanced), ..Default::default() };
        assert_eq!(shown(None, None, &chosen), (Some(Level::Balanced), None));
        assert_eq!(first_level(&chosen, computer, None), Some(Level::Balanced));
        // Set by the launcher, and then changed in the game
        let set = LauncherData { quality: Some(Level::High), quality_by_launcher: true, ..Default::default() };
        assert_eq!(shown(Some(&high), bsl, &set), (Some(Level::High), Some(Advice::Set)));
        assert_eq!(shown(Some(&high), None, &set), (Some(Level::High), None));
    }

    /// One after another: they share the folder of the game.
    #[tokio::test]
    async fn the_first_options_keep_those_of_the_modpack() {
        let client = Client::new();
        let (iris, zip) = (game_dir().join("config/iris.properties"), game_dir().join("shaderpacks/BSL_v10.1.10.zip"));
        let clean = || [options_file(), chosen_file(), iris.clone(), zip.clone()].iter().for_each(|f| drop(fs::remove_file(f)));
        clean();
        for (file, text) in [
            (default_options_file(), "version:5023\nlang:es_es\nrenderDistance:12\nkey_key.voice_chat:key.keyboard.v\n"),
            (game_dir().join("configureddefaults/config/iris.properties"), "disableUpdateMessage=true\nenableShaders=false\n"),
        ] {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
        let data = LauncherData { quality: Some(Level::Fast), ..Default::default() };
        assert_eq!(to_start(&data, Computer::default()), Some(Level::Fast));
        start(&client, Level::Fast, &data).await.unwrap();
        let options = fs::read_to_string(options_file()).unwrap();
        assert!(options.starts_with("version:5023\nlang:es_es\nrenderDistance:8\nkey_key.voice_chat:key.keyboard.v\n"));
        assert_eq!(level_of(&options, None), Some(Level::Fast));
        assert!(!iris.exists());
        assert_eq!(read_chosen(), Some(Level::Fast));
        // From then on they are of the player
        fs::write(options_file(), "renderDistance:20\n").unwrap();
        assert_eq!(to_start(&data, Computer::default()), None);
        let shown = |data: &LauncherData| {
            let quality = current(data, Computer::default());
            (quality.level, quality.changed)
        };
        assert_eq!(shown(&data), (Some(Level::Fast), true));
        // Another one chosen later in the game, which is then not told again what is saved here
        fs::write(chosen_file(), "balanced\n").unwrap();
        tell_game(&data);
        assert_eq!(shown(&data), (Some(Level::Balanced), true));
        assert_eq!(shown(&LauncherData::default()), (Some(Level::Balanced), true));
        // Chosen with a version that did not tell the game
        fs::remove_file(chosen_file()).unwrap();
        assert_eq!(shown(&LauncherData::default()), (None, false));
        tell_game(&LauncherData::default());
        assert!(!chosen_file().exists());
        tell_game(&data);
        assert_eq!(read_chosen(), Some(Level::Fast));

        // A powerful one, with BSL already downloaded: the options of Iris that come with the modpack are kept
        clean();
        let (new, powerful) = (LauncherData::default(), Computer { modest: None, powerful: true });
        assert_eq!(to_start(&new, powerful), Some(Level::High));
        fs::create_dir_all(zip.parent().unwrap()).unwrap();
        fs::write(&zip, "").unwrap();
        start(&client, Level::High, &new).await.unwrap();
        let options = fs::read_to_string(options_file()).unwrap();
        assert!(options.starts_with("version:5023\nlang:es_es\nrenderDistance:16\n"));
        assert_eq!(level_of(&options, get_active_shader().as_deref()), Some(Level::High));
        assert_eq!(fs::read_to_string(&iris).unwrap(), "disableUpdateMessage=true\nenableShaders=true\nshaderPack=BSL_v10.1.10.zip\n");
        assert_eq!(to_start(&new, powerful), None);
        // Turned off in the game, where Iris keeps the name of the pack: when it is chosen again, they are turned on
        fs::write(&iris, "enableShaders=false\nshaderPack=BSL_v10.1.10.zip\n").unwrap();
        assert_eq!(shown(&LauncherData { quality: Some(Level::High), ..Default::default() }), (Some(Level::High), true));
        choose(&client, Level::High, &new).await.unwrap();
        assert_eq!(fs::read_to_string(&iris).unwrap(), "enableShaders=true\nshaderPack=BSL_v10.1.10.zip\n");
        assert_eq!(shown(&new), (Some(Level::High), false));
        assert_eq!(read_chosen(), Some(Level::High));
        clean();
    }

    /// cargo test bsl_is_downloaded -- --ignored --nocapture
    #[tokio::test]
    #[ignore = "needs the internet"]
    async fn bsl_is_downloaded_the_first_time() {
        // With the modpack already in the folder, its own are used
        if !default_options_file().exists() {
            fs::create_dir_all(default_options_file().parent().unwrap()).unwrap();
            fs::write(default_options_file(), "version:5023\n").unwrap();
        }
        let client = Client::builder().user_agent("CalvosCraft-Launcher").build().unwrap();
        start(&client, Level::High, &LauncherData::default()).await.unwrap();
        let shader = get_active_shader();
        println!("{shader:?}");
        assert!(fs::metadata(game_dir().join("shaderpacks").join(shader.as_deref().unwrap())).unwrap().len() > 100_000);
        assert_eq!(level_of(&fs::read_to_string(options_file()).unwrap(), shader.as_deref()), Some(Level::High));
    }
}
