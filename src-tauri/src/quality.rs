//! Three levels of graphics instead of twenty options. They are written where the game keeps its own.

use crate::addons::{get_active_shader, install_modrinth_project, list_installed_addons, set_active_shader};
use crate::computer::{modest, Modest};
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Advice {
    /// The game has never been opened: it will start with `Fast`
    Start,
    /// It was started with `Fast`
    Set,
    /// Whoever was already playing keeps their options, and is only told about it
    Try,
}

#[derive(Debug, Clone, Serialize)]
pub struct Quality {
    /// The game creates its options the first time it is opened, with the ones of CalvosCraft. Before that, a level
    /// that needs nothing downloaded can be chosen, and it is applied then
    pub available: bool,
    /// None if no level has ever been chosen and the options are not those of any
    pub level: Option<Level>,
    /// The player has changed some of its options since then, in the game or in Extras
    pub changed: bool,
    /// Why this computer goes better with `Fast`
    pub modest: Option<Modest>,
    pub advice: Option<Advice>,
}

fn options_file() -> PathBuf {
    game_dir().join("options.txt")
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

/// What the options say comes first. If they are of no level, the last one chosen is still remembered.
fn quality_of(options: Option<&str>, shader: Option<&str>, data: &LauncherData, modest: Option<Modest>) -> Quality {
    let exact = options.and_then(|o| level_of(o, shader));
    let saved = data.quality;
    let far = |o: &str| {
        let distance = o.lines().find_map(|l| l.strip_prefix("renderDistance:")).and_then(|d| d.trim().parse::<u32>().ok());
        distance.is_some_and(|d| d > 8) || shader.is_some()
    };
    let advice = match options {
        _ if modest.is_none() || data.quality_advice_read => None,
        None => saved.is_none().then_some(Advice::Start),
        Some(_) if data.quality_by_launcher => (exact == Some(Level::Fast)).then_some(Advice::Set),
        Some(o) => (saved.is_none() && far(o)).then_some(Advice::Try),
    };
    let first = options.is_none().then(|| first_level(data, modest).unwrap_or(Level::Balanced));
    Quality { available: options.is_some(), level: exact.or(saved).or(first), changed: options.is_some() && exact.is_none() && saved.is_some(), modest, advice }
}

pub fn current(data: &LauncherData) -> Quality {
    quality_of(fs::read_to_string(options_file()).ok().as_deref(), get_active_shader().as_deref(), data, modest())
}

/// What the player has chosen or, without that, the one that suits a modest computer. None: the usual options.
fn first_level(data: &LauncherData, modest: Option<Modest>) -> Option<Level> {
    data.quality.or(modest.map(|_| Level::Fast))
}

/// Before the game is opened for the first time: its options with the level already set. If there are any, they are
/// of the player and nothing is touched.
pub fn start(data: &LauncherData) -> Option<Level> {
    if options_file().exists() {
        return None;
    }
    // The shaders of the high one are chosen with the game already installed
    let level = first_level(data, modest()).filter(|l| *l != Level::High)?;
    let options = fs::read_to_string(default_options_file()).ok()?;
    write_atomic(&options_file(), apply(&options, level).as_bytes(), false).ok()?;
    Some(level)
}

pub async fn choose(client: &Client, level: Level, state: &LauncherData) -> Result<(), String> {
    let Ok(options) = fs::read_to_string(options_file()) else {
        // It is saved and applied when the game is opened for the first time
        return if level == Level::High { Err("Abre el juego una vez para poder elegir «Alta calidad».".into()) } else { Ok(()) };
    };
    // First what may fail: without a connection there is no shader to download
    if level != Level::High {
        set_active_shader(None)?;
    } else if !get_active_shader().as_deref().is_some_and(is_bsl) {
        // Any other shader stays installed, to be able to go back to it in Extras
        match list_installed_addons("shader", state)?.iter().find(|s| is_bsl(&s.filename)) {
            Some(bsl) => set_active_shader(Some(&bsl.filename))?,
            None => {
                install_modrinth_project(client, "shader", SHADER, state).await?;
            }
        }
    }
    write_atomic(&options_file(), apply(&options, level).as_bytes(), false)
        .map_err(|e| format!("No se ha podido guardar la calidad: {e}"))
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
            let quality = quality_of(options, shader, &data, None);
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
        let computer = Some(Modest::Memory);
        let advice = |options: Option<&str>, data: &LauncherData, modest| {
            let quality = quality_of(options, None, data, modest);
            (quality.level, quality.advice)
        };
        let (usual, fast) = (apply("", Level::Balanced), apply("", Level::Fast));
        let new = LauncherData::default();
        assert_eq!(advice(None, &new, computer), (Some(Level::Fast), Some(Advice::Start)));
        assert_eq!(advice(None, &new, None), (Some(Level::Balanced), None));
        // Already playing
        assert_eq!(advice(Some(&usual), &new, computer), (Some(Level::Balanced), Some(Advice::Try)));
        assert_eq!(advice(Some(&usual), &new, None), (Some(Level::Balanced), None));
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
        assert_eq!(first_level(&read, computer), Some(Level::Fast));
        assert_eq!(first_level(&chosen, computer), Some(Level::Balanced));
        assert_eq!(first_level(&new, None), None);
    }

    #[test]
    fn the_first_options_keep_those_of_the_modpack() {
        let _ = fs::remove_file(options_file());
        fs::create_dir_all(default_options_file().parent().unwrap()).unwrap();
        fs::write(default_options_file(), "version:5023\nlang:es_es\nrenderDistance:12\nkey_key.voice_chat:key.keyboard.v\n").unwrap();
        let data = LauncherData { quality: Some(Level::Fast), ..Default::default() };
        assert_eq!(start(&data), Some(Level::Fast));
        let options = fs::read_to_string(options_file()).unwrap();
        assert!(options.starts_with("version:5023\nlang:es_es\nrenderDistance:8\nkey_key.voice_chat:key.keyboard.v\n"));
        assert_eq!(level_of(&options, None), Some(Level::Fast));
        // From then on they are of the player
        fs::write(options_file(), "renderDistance:20\n").unwrap();
        assert_eq!(start(&data), None);
        assert_eq!(fs::read_to_string(options_file()).unwrap(), "renderDistance:20\n");
        let _ = fs::remove_file(options_file());
    }
}
