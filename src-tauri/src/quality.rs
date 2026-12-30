//! Three levels of graphics instead of twenty options. They are written where the game keeps its own.

use crate::addons::{get_active_shader, install_modrinth_project, list_installed_addons, set_active_shader};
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

#[derive(Debug, Clone, Serialize)]
pub struct Quality {
    /// The game creates its options the first time it is opened, with the ones of CalvosCraft: before that they are not touched
    pub available: bool,
    /// None if no level has ever been chosen and the options are not those of any
    pub level: Option<Level>,
    /// The player has changed some of its options since then, in the game or in Extras
    pub changed: bool,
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

/// What the options say comes first. If they are of no level, the last one chosen is still remembered.
fn quality_of(options: Option<&str>, shader: Option<&str>, saved: Option<Level>) -> Quality {
    let exact = options.and_then(|o| level_of(o, shader));
    Quality { available: options.is_some(), level: exact.or(saved), changed: exact.is_none() && saved.is_some() }
}

pub fn current(saved: Option<Level>) -> Quality {
    quality_of(fs::read_to_string(options_file()).ok().as_deref(), get_active_shader().as_deref(), saved)
}

pub async fn choose(client: &Client, level: Level, state: &LauncherData) -> Result<Quality, String> {
    let options = fs::read_to_string(options_file()).map_err(|_| "Abre el juego una vez para poder elegir la calidad.".to_string())?;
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
        .map_err(|e| format!("No se ha podido guardar la calidad: {e}"))?;
    Ok(current(Some(level)))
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
            let quality = quality_of(options, shader, saved);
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
        assert_eq!(shown(None, None, None), (false, None, false));
    }
}
