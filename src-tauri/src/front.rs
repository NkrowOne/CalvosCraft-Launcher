//! The window of the game, in front of the others.
//!
//! Windows only lets a program put itself in front if the player has not touched anything since it was started.
//! The game takes a while to open: one click in the meantime, even in the launcher, and it stays behind.

use std::mem::{size_of, zeroed};
use std::ptr::null_mut;
use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{SendInput, INPUT, INPUT_MOUSE};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindow, GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible, SetForegroundWindow, SetWindowPos, ShowWindowAsync, GW_OWNER, HWND_NOTOPMOST, HWND_TOPMOST,
    SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_RESTORE,
};

struct Search {
    pid: u32,
    found: HWND,
}

fn owner(window: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(window, &mut pid) };
    pid
}

unsafe extern "system" fn look(window: HWND, search: LPARAM) -> BOOL {
    let search = &mut *(search as *mut Search);
    let main = IsWindowVisible(window) != 0 && GetWindow(window, GW_OWNER).is_null() && GetWindowTextLengthW(window) > 0;
    if main && owner(window) == search.pid {
        search.found = window;
        return 0;
    }
    1
}

fn window_of(pid: u32) -> Option<HWND> {
    let mut search = Search { pid, found: null_mut() };
    unsafe { EnumWindows(Some(look), &mut search as *mut Search as LPARAM) };
    (!search.found.is_null()).then_some(search.found)
}

/// Whether the player is in a window of this process.
pub fn is_in_front(pid: u32) -> bool {
    owner(unsafe { GetForegroundWindow() }) == pid
}

/// `false` if the program has no window yet.
pub fn bring(pid: u32) -> bool {
    let Some(window) = window_of(pid) else {
        return false;
    };
    unsafe {
        if IsIconic(window) != 0 {
            ShowWindowAsync(window, SW_RESTORE);
        }
        if GetForegroundWindow() == window {
            return true;
        }
        if SetForegroundWindow(window) == 0 || GetForegroundWindow() != window {
            // Windows gives permission to whoever sent the last input: this one does not move or press anything
            let mut nothing: INPUT = zeroed();
            nothing.r#type = INPUT_MOUSE;
            SendInput(1, &nothing, size_of::<INPUT>() as i32);
            SetForegroundWindow(window);
        }
        // Without permission it would at least be seen. It does not stay fixed above the others
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
        for place in [HWND_TOPMOST, HWND_NOTOPMOST] {
            SetWindowPos(window, place, 0, 0, 0, 0, flags);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::process::CommandExt;
    use std::process::{Child, Command};
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowRect, SetCursorPos};

    fn open(title: &str, x: i32) -> Child {
        let script = format!(
            "Add-Type -A System.Windows.Forms; $f = New-Object Windows.Forms.Form; $f.Text = '{title}'; \
             $f.StartPosition = 'Manual'; $f.Left = {x}; $f.Top = 100; $f.Width = 300; $f.Height = 300; \
             [Windows.Forms.Application]::Run($f)"
        );
        let no_console = 0x0800_0000;
        Command::new("powershell").args(["-NoProfile", "-Command", &script]).creation_flags(no_console).spawn().unwrap()
    }

    fn until(what: &str, check: impl Fn() -> bool) {
        let start = Instant::now();
        while !check() {
            assert!(start.elapsed() < Duration::from_secs(30), "{what}");
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// The player clicks on that window: from then on, the others have no permission.
    /// Another process does it, because whoever sends the click receives the permission.
    fn click(pid: u32) {
        let mut at: RECT = unsafe { zeroed() };
        unsafe { GetWindowRect(window_of(pid).unwrap(), &mut at) };
        let place = format!("{},{}", at.left + 150, at.top + 150);
        let test = ["--exact", "front::tests::one_click", "--ignored"];
        let clicked = Command::new(std::env::current_exe().unwrap()).args(test).env("CLICK", place).output().unwrap();
        assert!(clicked.status.success());
        until("the click does not arrive", || is_in_front(pid));
    }

    #[test]
    #[ignore = "part of the next one"]
    fn one_click() {
        let Ok(place) = std::env::var("CLICK") else {
            return;
        };
        let (x, y) = place.split_once(',').unwrap();
        unsafe {
            SetCursorPos(x.parse().unwrap(), y.parse().unwrap());
            for flag in [MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP] {
                let mut input: INPUT = zeroed();
                input.r#type = INPUT_MOUSE;
                input.Anonymous.mi.dwFlags = flag;
                SendInput(1, &input, size_of::<INPUT>() as i32);
            }
        }
    }

    #[test]
    #[ignore = "opens windows and moves the mouse"]
    fn the_game_goes_in_front_although_the_player_is_in_another_window() {
        let (mut game, mut other) = (open("Juego", 100), open("Otra", 600));
        until("no windows", || window_of(game.id()).is_some() && window_of(other.id()).is_some());
        for minimized in [false, true] {
            if minimized {
                unsafe { ShowWindowAsync(window_of(game.id()).unwrap(), 6) };
            }
            click(other.id());
            std::thread::sleep(Duration::from_millis(500));
            assert!(is_in_front(other.id()));
            assert!(bring(game.id()));
            until("the game stays behind", || is_in_front(game.id()));
            assert_eq!(unsafe { IsIconic(window_of(game.id()).unwrap()) }, 0);
        }
        // It does not stay fixed above the others
        click(other.id());
        assert!(is_in_front(other.id()));
        let _ = (game.kill(), other.kill());
        assert!(!bring(u32::MAX - 7));
    }
}
