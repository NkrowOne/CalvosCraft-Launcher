use crate::updater;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

/// After an update, the place of the previous window: "x,y,width,height,maximized"
pub const PLACE_VAR: &str = "CALVOSCRAFT_VENTANA";

pub fn main_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window("main")
}

/// Of the main screen, where the game opens.
pub fn screen_pixels(app: &AppHandle) -> Option<u64> {
    let size = *main_window(app)?.primary_monitor().ok()??.size();
    Some(u64::from(size.width) * u64::from(size.height))
}

pub fn place(window: &WebviewWindow) -> Option<String> {
    if window.is_minimized().unwrap_or(false) {
        return None;
    }
    let (at, size) = (window.outer_position().ok()?, window.inner_size().ok()?);
    let maximized = window.is_maximized().unwrap_or(false);
    Some(format!("{},{},{},{},{}", at.x, at.y, size.width, size.height, i32::from(maximized)))
}

fn parse(place: &str) -> Option<[i32; 5]> {
    let numbers: Vec<i32> = place.split(',').map(|n| n.parse().ok()).collect::<Option<_>>()?;
    let place: [i32; 5] = numbers.try_into().ok()?;
    (place[2] > 0 && place[3] > 0).then_some(place)
}

/// The window is created hidden, because until the page is drawn it would only be an empty rectangle.
pub fn prepare(app: &AppHandle, updating: bool) {
    let place = std::env::var(PLACE_VAR).ok();
    std::env::remove_var(PLACE_VAR);
    if let (Some(window), Some([x, y, width, height, maximized])) = (main_window(app), place.as_deref().and_then(parse)) {
        if maximized == 1 {
            let _ = window.maximize();
        } else {
            let _ = window.set_size(PhysicalSize::new(width, height));
            let _ = window.set_position(PhysicalPosition::new(x, y));
        }
    }
    // If the page never says that it is ready, it is shown as it is. After an update the previous window is still there
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(if updating { 10 } else { 4 }));
        reveal(&app);
        std::thread::sleep(Duration::from_secs(1));
        drawn(&app);
    });
}

pub fn reveal(app: &AppHandle) {
    static SHOWN: AtomicBool = AtomicBool::new(false);
    if SHOWN.swap(true, Ordering::SeqCst) {
        return;
    }
    if let Some(window) = main_window(app) {
        let _ = window.show();
    }
}

/// The page can already be seen. After an update, the previous window covers this one until now.
pub fn drawn(app: &AppHandle) {
    static DRAWN: AtomicBool = AtomicBool::new(false);
    if DRAWN.swap(true, Ordering::SeqCst) {
        return;
    }
    updater::note_ready();
    if let Some(window) = main_window(app) {
        let _ = window.set_focus();
    }
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn only_a_whole_place_is_used() {
        assert_eq!(parse("-1200,40,1160,720,0"), Some([-1200, 40, 1160, 720, 0]));
        for wrong in ["", "1,2,3", "1,2,0,720,0", "a,2,3,4,0"] {
            assert_eq!(parse(wrong), None);
        }
    }
}
