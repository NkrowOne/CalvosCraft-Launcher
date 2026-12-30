//! The page of the launcher (design, texts, images and music) can be newer than the program: it is downloaded from
//! GitHub, kept beside the data of the launcher and used instead of the one inside the program. If it is damaged or
//! does not manage to open, the previous one comes back.
//!
//! Each one is made for one version of the program, so a new program starts with its own page or with the one that
//! the previous program left downloaded for it.

use crate::net::{write_atomic, Hash};
use semver::Version;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::HashMap;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Duration;
use tauri::utils::assets::{AssetKey, AssetsIter, CspHash};
use tauri::{AppHandle, Assets, Context, Runtime};

/// The program that carries this code, and the version of the page inside it.
pub const PROGRAM: &str = env!("CARGO_PKG_VERSION");

/// Openings that a new page has to show itself. More than one, in case the computer is turned off meanwhile.
const CHANCES: u8 = 3;

/// From the moment the page has loaded. It normally takes less than one second.
const PATIENCE: Duration = Duration::from_secs(10);

type Files = HashMap<String, Vec<u8>>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Package {
    version: String,
    sha256: String,
}

/// The page for a program that is still going to be installed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Ahead {
    program: String,
    page: Package,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    program: String,
    /// Downloaded, for the next time the launcher is opened
    next: Option<Package>,
    current: Option<Package>,
    previous: Option<Package>,
    /// Openings of the current one without having been seen. Zero once it has
    tries: u8,
    /// They did not work in this computer: they are not downloaded again
    rejected: Vec<String>,
    ahead: Option<Ahead>,
}

struct Store {
    dir: PathBuf,
    saved: Saved,
    /// Those of `saved.current`. What is missing here comes from the program
    files: Option<Arc<Files>>,
}

impl Store {
    fn open(dir: PathBuf, program: &str) -> Self {
        let saved: Saved = fs::read(dir.join("estado.json"))
            .ok()
            .and_then(|json| serde_json::from_slice(&json).ok())
            .unwrap_or_default();
        let mut store = Store { dir, saved, files: None };
        if store.saved.program != program {
            let next = store.saved.ahead.take().filter(|a| a.program == program).map(|a| a.page);
            store.saved = Saved { program: program.to_string(), next, ..Saved::default() };
            store.clean();
        }
        store.promote();
        store.settle();
        store
    }

    fn file(&self, version: &str) -> PathBuf {
        self.dir.join(format!("{version}.zip"))
    }

    fn save(&self) {
        // If it cannot be written, the worst that happens is that it is downloaded again
        if let Ok(json) = serde_json::to_vec_pretty(&self.saved) {
            let _ = write_atomic(&self.dir.join("estado.json"), &json, false);
        }
    }

    /// Removes the packages that are no longer going to be used.
    fn clean(&self) {
        let ahead = self.saved.ahead.as_ref().map(|a| &a.page);
        let kept: Vec<PathBuf> = [self.saved.next.as_ref(), self.saved.current.as_ref(), self.saved.previous.as_ref(), ahead]
            .into_iter()
            .flatten()
            .map(|p| self.file(&p.version))
            .collect();
        for entry in fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "zip") && !kept.contains(&path) {
                let _ = fs::remove_file(path);
            }
        }
    }

    /// The one that was waiting becomes the current one, still to be seen.
    fn promote(&mut self) -> bool {
        let Some(next) = self.saved.next.take() else {
            return false;
        };
        let last = self.saved.current.replace(next);
        if self.saved.tries == 0 {
            self.saved.previous = last;
        }
        self.saved.tries = 1;
        true
    }

    /// Reads the current one or, if it cannot be used, the previous one or none.
    fn settle(&mut self) {
        self.files = None;
        while let Some(package) = self.saved.current.clone() {
            if self.saved.tries > CHANCES {
                self.reject();
                return;
            }
            match read_package(&self.file(&package.version), &package.sha256) {
                Ok(files) => {
                    if self.saved.tries > 0 {
                        self.saved.tries += 1;
                    }
                    self.files = Some(Arc::new(files));
                    break;
                }
                Err(_) => self.step_back(), // Damaged in this computer: it can be downloaded again
            }
        }
        self.save();
    }

    fn step_back(&mut self) {
        self.saved.current = self.saved.previous.take();
        self.saved.tries = 0;
    }

    /// It does not work: the previous one comes back. False if it was already the one inside the program.
    fn reject(&mut self) -> bool {
        let Some(bad) = self.saved.current.take() else {
            return false;
        };
        self.saved.rejected.push(bad.version);
        self.step_back();
        self.settle();
        self.clean();
        true
    }

    fn confirm(&mut self) {
        if self.saved.tries > 0 {
            self.saved.tries = 0;
            self.save();
            self.clean();
        }
    }

    fn stage(&mut self, version: &str, sha256: &str) -> io::Result<()> {
        read_package(&self.file(version), sha256)?;
        self.saved.next = Some(Package { version: version.into(), sha256: sha256.into() });
        self.save();
        Ok(())
    }

    fn stage_ahead(&mut self, program: &str, version: &str, sha256: &str) -> io::Result<()> {
        read_package(&self.file(version), sha256)?;
        let page = Package { version: version.into(), sha256: sha256.into() };
        self.saved.ahead = Some(Ahead { program: program.into(), page });
        self.save();
        Ok(())
    }

    fn version(&self) -> &str {
        self.saved.current.as_ref().map_or(&self.saved.program, |p| &p.version)
    }

    fn wants(&self, version: &str) -> bool {
        let newer = |than: &str| matches!((Version::parse(version), Version::parse(than)), (Ok(a), Ok(b)) if a > b);
        newer(&self.saved.program) && newer(self.version()) && !self.saved.rejected.iter().any(|r| r == version)
    }
}

/// Whole and in memory: nothing can change in the disk between checking it and using it.
fn read_package(path: &Path, sha256: &str) -> io::Result<Files> {
    let bytes = fs::read(path)?;
    if !Hash::Sha256(sha256.to_string()).matches(&bytes) {
        return Err(io::Error::other("la huella no coincide"));
    }
    let mut archive = zip::ZipArchive::new(io::Cursor::new(bytes))?;
    let mut files = Files::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        if entry.is_file() {
            let mut content = Vec::new();
            entry.read_to_end(&mut content)?;
            files.insert(format!("/{}", entry.name()), content);
        }
    }
    if !files.contains_key("/index.html") {
        return Err(io::Error::other("falta la página"));
    }
    Ok(files)
}

fn store() -> MutexGuard<'static, Store> {
    static STORE: OnceLock<Mutex<Store>> = OnceLock::new();
    STORE
        .get_or_init(|| Mutex::new(Store::open(crate::config::data_dir().join("interfaz"), PROGRAM)))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// What the player sees as the version of the launcher.
pub fn version() -> String {
    store().version().to_string()
}

pub fn file(version: &str) -> PathBuf {
    store().file(version)
}

/// Whether it is newer than the one in use and has not failed here before.
pub fn wants(version: &str) -> bool {
    store().wants(version)
}

/// Already downloaded in its place: from now on it is used the next time the launcher is opened.
pub fn stage(version: &str, sha256: &str) -> Result<(), String> {
    store().stage(version, sha256).map_err(|e| format!("No se han podido preparar las novedades: {e}"))
}

/// The same, for the program that is about to be installed: it opens already with its last page.
pub fn stage_ahead(program: &str, version: &str, sha256: &str) -> Result<(), String> {
    store().stage_ahead(program, version, sha256).map_err(|e| format!("No se han podido preparar las novedades: {e}"))
}

/// Without waiting for the next time: the same window loads the new page.
pub fn apply(app: &AppHandle, version: &str) -> Result<(), String> {
    {
        let mut store = store();
        if store.promote() {
            store.settle();
        }
        if store.version() != version {
            return Err("No se han podido aplicar las novedades. Se conserva la versión anterior.".into());
        }
    }
    reload(app);
    Ok(())
}

fn reload(app: &AppHandle) {
    if let Some(window) = crate::window::main_window(app) {
        let _ = window.reload();
    }
}

/// The page can be seen.
pub fn confirm() {
    store().confirm();
}

/// The page has failed. False if there is no other to use.
pub fn reject(app: &AppHandle) -> bool {
    let changed = store().reject();
    if changed {
        reload(app);
    }
    changed
}

/// A page that has loaded and does not show anything is not going to say so itself.
pub fn watch(app: &AppHandle) {
    let waiting = || {
        let store = store();
        (store.saved.tries > 0).then(|| store.version().to_string())
    };
    let Some(version) = waiting() else {
        return;
    };
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(PATIENCE);
        if waiting() == Some(version) {
            reject(&app);
        }
    });
}

/// Serves the downloaded page and, for whatever it does not bring, the files inside the program.
struct Pages<R: Runtime> {
    inside: Option<Box<dyn Assets<R>>>,
}

fn downloaded() -> Option<Arc<Files>> {
    store().files.clone()
}

impl<R: Runtime> Assets<R> for Pages<R> {
    fn get(&self, key: &AssetKey) -> Option<Cow<'_, [u8]>> {
        let newer = downloaded().and_then(|files| files.get(key.as_ref()).cloned());
        newer.map(Cow::Owned).or_else(|| self.inside.as_ref()?.get(key))
    }

    fn iter(&self) -> Box<AssetsIter<'_>> {
        self.inside.as_ref().map_or_else(|| Box::new(std::iter::empty()) as _, |a| a.iter())
    }

    fn csp_hashes(&self, html_path: &AssetKey) -> Box<dyn Iterator<Item = CspHash<'_>> + '_> {
        // Those of the program belong to its own page
        match &self.inside {
            Some(inside) if downloaded().is_none() => inside.csp_hashes(html_path),
            _ => Box::new(std::iter::empty()),
        }
    }
}

pub fn serve<R: Runtime>(context: &mut Context<R>) {
    let inside = context.set_assets(Box::new(Pages { inside: None }));
    context.set_assets(Box::new(Pages { inside: Some(inside) }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::io::Write;

    fn folder() -> PathBuf {
        std::env::temp_dir().join(format!("José D'Artagnan {}", uuid::Uuid::new_v4()))
    }

    fn package(files: &[(&str, &str)]) -> (Vec<u8>, String) {
        let mut zip = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
        for (name, text) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        let bytes = zip.finish().unwrap().into_inner();
        let sha256 = hex::encode(Sha256::digest(&bytes));
        (bytes, sha256)
    }

    fn give(store: &mut Store, version: &str) {
        let (bytes, sha256) = package(&[("index.html", version), ("img/a.png", "a")]);
        write_atomic(&store.file(version), &bytes, false).unwrap();
        store.stage(version, &sha256).unwrap();
    }

    fn page(store: &Store) -> Option<String> {
        store.files.as_ref().map(|f| String::from_utf8(f["/index.html"].clone()).unwrap())
    }

    /// 1.4.1 already seen and 1.4.2 downloaded.
    fn with_two() -> (PathBuf, Store) {
        let dir = folder();
        let mut store = Store::open(dir.clone(), "1.4.0");
        assert_eq!((store.version(), page(&store)), ("1.4.0", None));
        give(&mut store, "1.4.1");
        assert_eq!(store.version(), "1.4.0");
        let mut store = Store::open(dir.clone(), "1.4.0");
        store.confirm();
        give(&mut store, "1.4.2");
        assert_eq!(page(&store).unwrap(), "1.4.1");
        (dir, store)
    }

    #[test]
    fn it_is_used_the_next_time_and_only_the_last_two_stay() {
        let (dir, _) = with_two();
        let mut store = Store::open(dir.clone(), "1.4.0");
        assert_eq!((store.version(), page(&store).unwrap().as_str()), ("1.4.2", "1.4.2"));
        assert!(store.wants("1.4.3") && !store.wants("1.4.2") && !store.wants("1.3.9") && !store.wants("algo"));
        store.confirm();
        give(&mut store, "1.4.3");
        assert!(store.promote());
        store.settle();
        store.confirm();
        assert!(!store.file("1.4.1").exists() && store.file("1.4.2").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_previous_one_comes_back_if_the_new_one_is_not_seen() {
        let (dir, _) = with_two();
        for _ in 0..CHANCES {
            assert_eq!(Store::open(dir.clone(), "1.4.0").version(), "1.4.2");
        }
        let mut store = Store::open(dir.clone(), "1.4.0");
        assert_eq!((store.version(), page(&store).unwrap().as_str()), ("1.4.1", "1.4.1"));
        assert!(!store.wants("1.4.2") && store.wants("1.4.3"));
        // And from there, to the one inside the program
        assert!(store.reject());
        assert_eq!((store.version(), page(&store)), ("1.4.0", None));
        assert!(!store.reject());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_new_one_that_fails_does_not_take_the_place_of_the_last_good_one() {
        let (dir, _) = with_two();
        let mut store = Store::open(dir.clone(), "1.4.0"); // 1.4.2, not seen
        give(&mut store, "1.4.3");
        let mut store = Store::open(dir.clone(), "1.4.0");
        assert_eq!(store.version(), "1.4.3");
        store.reject();
        assert_eq!(store.version(), "1.4.1");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_damaged_or_altered_file_is_not_used() {
        let (dir, mut store) = with_two();
        let (other, _) = package(&[("index.html", "ajena")]);
        fs::write(store.file("1.4.2"), &other).unwrap();
        let reopened = Store::open(dir.clone(), "1.4.0");
        assert_eq!(reopened.version(), "1.4.1");
        assert!(reopened.wants("1.4.2")); // It can be downloaded again
        assert!(store.stage("1.4.2", &"0".repeat(64)).is_err());
        let (empty, sha256) = package(&[("otra.html", "")]);
        fs::write(store.file("1.4.3"), empty).unwrap();
        assert!(store.stage("1.4.3", &sha256).is_err());
        fs::write(dir.join("estado.json"), "{").unwrap();
        assert_eq!(Store::open(dir.clone(), "1.4.0").version(), "1.4.0");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_new_program_starts_with_its_own_page() {
        let (dir, _) = with_two();
        let store = Store::open(dir.clone(), "1.5.0");
        assert_eq!((store.version(), page(&store)), ("1.5.0", None));
        assert!(!store.file("1.4.1").exists() && !store.file("1.4.2").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_new_program_can_open_with_the_page_that_was_left_for_it() {
        for (installed, seen) in [("1.5.0", "1.5.2"), ("1.6.0", "1.6.0")] {
            let (dir, mut store) = with_two();
            let (bytes, sha256) = package(&[("index.html", "1.5.2")]);
            write_atomic(&store.file("1.5.2"), &bytes, false).unwrap();
            store.stage_ahead("1.5.0", "1.5.2", &sha256).unwrap();
            // While it is not installed, everything goes on as it was
            let mut store = Store::open(dir.clone(), "1.4.0");
            assert_eq!(store.version(), "1.4.2");
            store.confirm();
            let mut store = Store::open(dir.clone(), installed);
            assert_eq!(store.version(), seen);
            assert_eq!(store.file("1.5.2").exists(), installed == "1.5.0");
            // If it is not seen, the one inside the program
            store.reject();
            assert_eq!((store.version(), page(&store)), (installed, None));
            fs::remove_dir_all(dir).unwrap();
        }
    }
}
