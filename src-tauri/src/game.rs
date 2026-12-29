//! The game once it is open: the launcher closes and, if the player wants, comes back at the end.
//!
//! What is needed to come back is in a file, because by then it is another process that reads it.

use crate::config::{data_dir, game_dir};
use crate::net::write_atomic;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use sysinfo::{Pid, ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System};

/// With this argument there is no window until the game ends.
const WAIT_FLAG: &str = "--esperar-al-juego";
const POLL: Duration = Duration::from_secs(1);
const LOG_LINES: usize = 400;
const LOG_BYTES: u64 = 256 * 1024;

/// Only one game at a time: two would write to the same folder. It is released when dropped.
pub struct GameLock(Arc<AtomicBool>);

impl GameLock {
    pub fn take(flag: &Arc<AtomicBool>) -> Result<Self, String> {
        if flag.swap(true, Ordering::SeqCst) {
            return Err("El juego ya está abierto o iniciándose.".into());
        }
        Ok(Self(flag.clone()))
    }
}

impl Drop for GameLock {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OpenGame {
    pid: u32,
    /// Seconds since 1970, to tell it from another program that later gets the same number
    started: u64,
    /// Someone is waiting to open the launcher when it ends
    reopen: bool,
}

fn record_file() -> PathBuf {
    data_dir().join("juego-abierto.json")
}

fn log_file() -> PathBuf {
    data_dir().join("juego.log")
}

/// What Minecraft writes when it starts to close: "[20:50:59] [Render thread/INFO]: Stopping!".
/// In a chat message, the text after the header is never just that.
fn is_closing_line(line: &str) -> bool {
    line.split_once("]: ").is_some_and(|(header, text)| header.contains("[Render thread/") && text == "Stopping!")
}

fn start_time(pid: u32) -> Option<u64> {
    let pid = Pid::from_u32(pid);
    let mut sys = System::new();
    sys.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), true, ProcessRefreshKind::nothing());
    sys.process(pid).filter(|p| p.status() != ProcessStatus::Zombie).map(|p| p.start_time())
}

impl OpenGame {
    pub fn new(pid: u32) -> Self {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        Self { pid, started: start_time(pid).unwrap_or(now), reopen: false }
    }

    fn load() -> Option<Self> {
        serde_json::from_slice(&fs::read(record_file()).ok()?).ok()
    }

    pub fn save(&self) {
        if let Ok(json) = serde_json::to_vec(self) {
            let _ = write_atomic(&record_file(), &json, true);
        }
    }

    fn is_running(&self) -> bool {
        start_time(self.pid).is_some_and(|t| t.abs_diff(self.started) <= 5)
    }

    pub fn wait(&self) {
        while self.is_running() {
            std::thread::sleep(POLL);
        }
    }

    /// The report that Minecraft or Java leave when they fail. The exit code is lost with the old launcher.
    fn crash_report(&self, game_dir: &Path) -> Option<PathBuf> {
        let since = UNIX_EPOCH + Duration::from_secs(self.started);
        let modified = |f: PathBuf| Some((fs::metadata(&f).ok()?.modified().ok().filter(|t| *t >= since)?, f));
        let reports = fs::read_dir(game_dir.join("crash-reports")).into_iter().flatten().flatten().map(|f| f.path());
        let java = Some(game_dir.join(format!("hs_err_pid{}.log", self.pid))).filter(|_| !self.was_closing(game_dir));
        reports.chain(java).filter_map(modified).max().map(|(_, f)| f)
    }

    /// Whether the player had already closed the game. Java can fail while it closes, for example if a font was
    /// still loading: nothing is lost, because the world and the options are already saved.
    pub fn was_closing(&self, game_dir: &Path) -> bool {
        let log = game_dir.join("logs/latest.log");
        let since = UNIX_EPOCH + Duration::from_secs(self.started);
        fs::metadata(&log).and_then(|m| m.modified()).is_ok_and(|t| t >= since)
            && last_lines(&log).unwrap_or_default().iter().any(|l| is_closing_line(l))
    }

    /// Leaves a small process without a window that opens the launcher when the game ends.
    pub fn reopen_at_the_end(mut self) {
        self.reopen = true;
        self.save();
        let program = std::env::var_os("APPIMAGE").map(PathBuf::from).or_else(|| std::env::current_exe().ok());
        if let Some(program) = program {
            let _ = Command::new(program)
                .arg(WAIT_FLAG)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
        }
    }
}

/// The first thing the program does. `false` if it only had to wait and nobody needs the window any more:
/// the player has opened the launcher meanwhile, and has already seen how the game ended.
pub fn wait_if_asked() -> bool {
    if !std::env::args().any(|a| a == WAIT_FLAG) {
        return true;
    }
    let Some(game) = OpenGame::load() else {
        return false;
    };
    game.wait();
    OpenGame::load().is_some_and(|now| now == game && now.reopen)
}

/// What the launcher finds when it opens.
pub enum Found {
    Nothing,
    Running(OpenGame),
    /// With the report, if it failed
    Ended(Option<PathBuf>),
}

pub fn find() -> Found {
    let Some(mut game) = OpenGame::load() else {
        return Found::Nothing;
    };
    if !game.is_running() {
        return Found::Ended(end(&game));
    }
    game.reopen = false; // This window is already here
    game.save();
    Found::Running(game)
}

/// Forgets the game and gives its report if it failed.
pub fn end(game: &OpenGame) -> Option<PathBuf> {
    let _ = fs::remove_file(record_file());
    game.crash_report(&game_dir())
}

/// Where the game writes its messages: a pipe would break when the launcher closes.
pub fn new_log() -> io::Result<(File, File)> {
    let file = File::create(log_file())?;
    Ok((file.try_clone()?, file))
}

pub fn add_to_log(line: &str) {
    if let Ok(mut file) = File::options().append(true).open(log_file()) {
        let _ = writeln!(file, "{line}");
    }
}

fn last_lines(path: &Path) -> io::Result<Vec<String>> {
    let mut file = File::open(path)?;
    let skipped = file.metadata()?.len().saturating_sub(LOG_BYTES);
    file.seek(SeekFrom::Start(skipped))?;
    let mut bytes = Vec::new();
    file.take(LOG_BYTES).read_to_end(&mut bytes)?;
    let text = String::from_utf8_lossy(&bytes);
    // The first one is cut in half if something was skipped
    let lines: Vec<_> = text.lines().skip(usize::from(skipped > 0)).collect();
    Ok(lines[lines.len().saturating_sub(LOG_LINES)..].iter().map(|l| l.to_string()).collect())
}

pub fn read_log() -> Vec<String> {
    last_lines(&log_file()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("calvoscraft-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn only_one_game_at_a_time() {
        let flag = Arc::new(AtomicBool::new(false));
        let first = GameLock::take(&flag).unwrap();
        assert!(GameLock::take(&flag).is_err());
        drop(first);
        assert!(GameLock::take(&flag).is_ok());
    }

    #[test]
    fn a_game_is_not_confused_with_another_program() {
        let me = OpenGame::new(std::process::id());
        assert!(me.is_running());
        assert!(!OpenGame { started: me.started - 60, ..me.clone() }.is_running());
        assert!(!OpenGame { pid: u32::MAX - 7, ..me }.is_running());
    }

    #[test]
    fn it_waits_until_the_game_ends() {
        let mut child = if cfg!(windows) {
            Command::new("ping").args(["-n", "4", "127.0.0.1"]).stdout(Stdio::null()).spawn().unwrap()
        } else {
            Command::new("sleep").arg("2").spawn().unwrap()
        };
        let game = OpenGame::new(child.id());
        assert!(game.is_running());
        let since = std::time::Instant::now();
        game.wait();
        assert!(since.elapsed() > Duration::from_secs(1));
        child.wait().unwrap();
    }

    #[test]
    fn only_a_report_of_this_game_means_that_it_failed() {
        let dir = folder();
        let mut game = OpenGame::new(std::process::id());
        assert!(game.crash_report(&dir).is_none());
        write_atomic(&dir.join("crash-reports/crash.txt"), b"x", false).unwrap();
        assert_eq!(game.crash_report(&dir), Some(dir.join("crash-reports/crash.txt")));
        game.started += 3600; // The report was already there
        assert!(game.crash_report(&dir).is_none());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_failure_while_closing_is_not_a_crash() {
        let dir = folder();
        let mut game = OpenGame::new(std::process::id());
        let log = |text: &str| write_atomic(&dir.join("logs/latest.log"), text.as_bytes(), false).unwrap();
        write_atomic(&dir.join(format!("hs_err_pid{}.log", game.pid)), b"x", false).unwrap();
        assert!(game.crash_report(&dir).is_some()); // Without a log
        log("[20:49:53] [Render thread/INFO]: [CHAT] <Calvo> [Render thread/INFO]: Stopping!\n");
        assert!(game.crash_report(&dir).is_some()); // While playing
        log("[20:50:59] [Render thread/INFO]: Stopping!\r\n[20:51:00] [Render thread/INFO]: Stopping JEI\r\n");
        assert!(game.crash_report(&dir).is_none());
        write_atomic(&dir.join("crash-reports/crash.txt"), b"x", false).unwrap();
        assert!(game.crash_report(&dir).is_some()); // Minecraft itself says that it failed
        game.started += 3600; // The log is of another game
        assert!(!game.was_closing(&dir));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_log_shows_the_end() {
        let path = folder().join("juego.log");
        let text: String = (0..60_000).map(|i| format!("línea {i}\n")).collect();
        fs::write(&path, text).unwrap();
        let lines = last_lines(&path).unwrap();
        assert_eq!((lines.len(), lines[LOG_LINES - 1].as_str()), (LOG_LINES, "línea 59999"));
        fs::write(&path, "una\ndos\n").unwrap();
        assert_eq!(last_lines(&path).unwrap(), ["una", "dos"]);
    }
}
