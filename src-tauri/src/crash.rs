//! Why the game has failed, in terms the player can act on, and a report to ask for help with.

use crate::addons::{get_active_shader, list_installed_addons};
use crate::config::LauncherData;
use crate::game::read_log;
use serde::Serialize;
use std::fs;
use std::path::Path;

const REPORT_LINES: usize = 80;
const LOG_LINES: usize = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Cause {
    /// The game needed more memory than it had
    Memory,
    /// The computer could not give it the memory asked for
    TooMuchMemory,
    Disk,
    Mods,
    Shader,
    Graphics,
    Files,
    Unknown,
}

impl Cause {
    fn label(self) -> &'static str {
        match self {
            Cause::Memory => "falta de memoria",
            Cause::TooMuchMemory => "memoria asignada excesiva",
            Cause::Disk => "disco lleno",
            Cause::Mods => "mod no compatible",
            Cause::Shader => "shader",
            Cause::Graphics => "tarjeta gráfica",
            Cause::Files => "archivos dañados",
            Cause::Unknown => "desconocida",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Crash {
    pub cause: Cause,
    pub report: String,
}

/// `report` is what Minecraft or Java write when they fail, and `log` what the game was saying.
/// The log is full of harmless warnings, so only what is never one is looked for in it.
fn find_cause(report: &str, log: &str, own_mods: bool, shader: bool) -> Cause {
    let anywhere = |words: &[&str]| words.iter().any(|w| report.contains(w) || log.contains(w));
    let reported = |words: &[&str]| words.iter().any(|w| report.contains(w));
    if anywhere(&["insufficient memory for the Java Runtime", "Could not reserve enough space"]) {
        Cause::TooMuchMemory
    } else if anywhere(&["java.lang.OutOfMemoryError"]) {
        Cause::Memory
    } else if anywhere(&["No space left on device", "not enough space on the disk", "Espacio en disco insuficiente"]) {
        Cause::Disk
    } else if anywhere(&["Incompatible mods found", "Some of your mods are incompatible"]) {
        if own_mods { Cause::Mods } else { Cause::Files }
    } else if shader && reported(&["ShaderCompileException", "net.irisshaders.iris.gl.shader", "net.irisshaders.iris.shaderpack"]) {
        Cause::Shader
    } else if anywhere(&["Pixel format not accelerated", "does not appear to support OpenGL"])
        || reported(&["[nvoglv", "[atio", "[amdvlk", "[ig4", "[ig7", "[ig8", "[ig9", "[ig1", "[igxe", "[libGL", "[libnvidia"])
    {
        Cause::Graphics
    } else if reported(&["ZipException", "NoClassDefFoundError", "ClassNotFoundException", "NoSuchMethodError", "MixinApplyError"]) {
        if own_mods { Cause::Mods } else { Cause::Files }
    } else {
        Cause::Unknown
    }
}

/// Of a Java report only the beginning is taken: the rest includes the command line, with the session.
fn readable_part(report: &str, from_java: bool) -> Vec<&str> {
    report.lines().filter(|l| !from_java || l.starts_with('#')).take(REPORT_LINES).collect()
}

/// It is going to be shown to other people.
fn without_secrets(text: String, data: &LauncherData, home: Option<&Path>) -> String {
    let mut clean = text;
    let secrets = data.accounts.iter().flat_map(|a| [&a.password, &a.access_token, &a.refresh_token]).flatten();
    for secret in secrets.filter(|s| s.len() >= 4) {
        clean = clean.replace(secret.as_str(), "•••");
    }
    if let Some(home) = home.and_then(Path::to_str).filter(|h| h.len() > 3) {
        clean = clean.replace(home, "~").replace(&home.replace('\\', "/"), "~").replace(&home.replace('\\', "\\\\"), "~");
    }
    clean
}

pub fn explain(file: Option<&Path>, data: &LauncherData) -> Crash {
    let report = file.and_then(|f| fs::read(f).ok()).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let from_java = file.and_then(Path::extension).is_some_and(|e| e == "log");
    let log = read_log();
    let own: Vec<String> = list_installed_addons("mod", data)
        .unwrap_or_default()
        .into_iter()
        .filter(|m| !m.managed_by_modpack && m.active)
        .map(|m| m.filename)
        .collect();
    let shader = get_active_shader();
    let cause = find_cause(&report, &log.join("\n"), !own.is_empty(), shader.is_some());
    let or_none = |s: String| if s.is_empty() { "ninguno".to_string() } else { s };
    let hosts_status = match crate::hosts::check() {
        Some(issue) => format!("bloquea {}", issue.domains.join(", ")),
        None => "correcto".to_string(),
    };
    let text = format!(
        "CalvosCraft Launcher {} ({} {})\nCausa probable: {}\nMemoria asignada: {} MB\nModpack: {}\nShader: {}\nMods añadidos: {}\nArchivo hosts: {}\n\n--- Informe ---\n{}\n\n--- Registro ---\n{}\n",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        cause.label(),
        data.settings.ram_mb,
        data.installed_modpack_version.as_deref().unwrap_or("sin instalar"),
        or_none(shader.unwrap_or_default()),
        or_none(own.join(", ")),
        hosts_status,
        readable_part(&report, from_java).join("\n"),
        log[log.len().saturating_sub(LOG_LINES)..].join("\n"),
    );
    let home = directories::UserDirs::new().map(|d| d.home_dir().to_path_buf());
    Crash { cause, report: without_secrets(text, data, home.as_deref()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_failure_has_its_cause() {
        let cases = [
            ("java.lang.OutOfMemoryError: Java heap space", "", false, false, Cause::Memory),
            ("", "Error: Could not reserve enough space for object heap", false, false, Cause::TooMuchMemory),
            ("", "java.io.IOException: No space left on device", false, false, Cause::Disk),
            ("", "Incompatible mods found!", true, false, Cause::Mods),
            ("", "Incompatible mods found!", false, false, Cause::Files),
            ("at net.irisshaders.iris.gl.shader.GlShader", "", false, true, Cause::Shader),
            ("at net.irisshaders.iris.gl.shader.GlShader", "", false, false, Cause::Unknown),
            ("# C  [nvoglv64.dll+0x1234]", "", false, false, Cause::Graphics),
            ("java.lang.NoClassDefFoundError: a/B", "", true, false, Cause::Mods),
            ("java.lang.NullPointerException", "ClassNotFoundException: aviso sin importancia", true, true, Cause::Unknown),
        ];
        for (report, log, own_mods, shader, cause) in cases {
            assert_eq!(find_cause(report, log, own_mods, shader), cause, "{report}{log}");
        }
    }

    #[test]
    fn the_report_can_be_shown_to_anyone() {
        let java = "# A fatal error\n# C  [a.dll]\nCommand Line: --accessToken secreto";
        assert_eq!(readable_part(java, true), ["# A fatal error", "# C  [a.dll]"]);
        let data: LauncherData = serde_json::from_str(
            r#"{"accounts": [{"id": "a", "username": "Calvo", "uuid": "u", "kind": "calvoscraft", "password_enc": "IA0NR11Adw=="}]}"#,
        )
        .unwrap();
        let text = "clave cla1234 en C:\\Users\\Ana\\juego y C:/Users/Ana/otro".to_string();
        assert_eq!(without_secrets(text, &data, Some(Path::new("C:\\Users\\Ana"))), "clave ••• en ~\\juego y ~/otro");
    }
}
