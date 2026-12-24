//! F10 and Alt don't stop a window. Windows answers both with its keyboard menu: the window's thread then waits in a
//! loop of its own until a click, and everything that thread hands on (each answer to the page, each event) waits with
//! it. gachamod's windows have no such menu. The menu over the game got F10 with every reload it asked for, and stood
//! still ("Switching") until the player clicked it. Owner: INGAME area.
use tauri::{Runtime, WebviewWindow};

/// The window never goes into the keyboard menu. Called once, right after it was made. Alt+Space, which opens the menu
/// with Move and Close, still works.
#[cfg(windows)]
pub fn off<R: Runtime>(w: &WebviewWindow<R>) {
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{SC_KEYMENU, WM_NCDESTROY, WM_SYSCOMMAND};
    const ID: usize = 0x676d_6b6d;

    unsafe extern "system" fn quiet(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
        // the low four bits are Windows' own; the letter that came with it is in `lp`
        if msg == WM_SYSCOMMAND && wp.0 as u32 & 0xfff0 == SC_KEYMENU && lp.0 != b' ' as isize { return LRESULT(0); }
        // SAFETY: the same window and proc that `off` put in, on its own thread.
        unsafe {
            if msg == WM_NCDESTROY { let _ = RemoveWindowSubclass(h, Some(quiet), ID); }
            DefSubclassProc(h, msg, wp, lp)
        }
    }

    let Ok(h) = w.hwnd() else { return };
    let h = h.0 as isize;
    // only the window's own thread can do this
    let _ = w.run_on_main_thread(move || {
        // SAFETY: on the window's thread; a window that is gone makes the call fail.
        let _ = unsafe { SetWindowSubclass(HWND(h as *mut _), Some(quiet), ID, 0) };
    });
}
#[cfg(not(windows))]
pub fn off<R: Runtime>(_w: &WebviewWindow<R>) {}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() { sources(&p, out); } else if p.extension().is_some_and(|x| x == "rs") { out.push(p); }
        }
    }

    /// Every window gachamod makes gets `off`, from the function that makes it: one without it stops all of them, since
    /// they share a thread. A new window has to be added here with where it gets it.
    #[test]
    fn no_window_is_made_without_it() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        sources(&src, &mut files);
        let mut made = 0;
        for f in files.iter().filter(|f| f.file_name().is_none_or(|n| n != "keymenu.rs")) {
            let text = std::fs::read_to_string(f).unwrap();
            // each function on its own: from one that starts at the left edge to the next
            let starts: Vec<usize> = std::iter::once(0).chain(text.match_indices("\nfn ").chain(text.match_indices("\npub fn ")).chain(text.match_indices("\npub async fn "))
                .chain(text.match_indices("\nasync fn ")).chain(text.match_indices("\npub(crate) fn ")).map(|(i, _)| i)).collect();
            let mut starts = starts;
            starts.sort_unstable();
            for (k, &a) in starts.iter().enumerate() {
                let body = &text[a..starts.get(k + 1).copied().unwrap_or(text.len())];
                let windows = body.matches("WindowBuilder::new(").count() + body.matches("WindowBuilder::from_config(").count();
                if windows == 0 { continue; }
                made += windows;
                assert!(body.contains("keymenu::off(&w)"), "{} makes a window without keymenu::off:{}", f.display(), body.lines().take(2).collect::<Vec<_>>().join(" "));
            }
        }
        assert_eq!(made, 3, "the main window, the menu over the game, and GameBanana's sign-in");
        // windows from tauri.conf.json would be made by Tauri itself, without it
        let conf: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tauri.conf.json")).unwrap()).unwrap();
        for w in conf["app"]["windows"].as_array().unwrap() { assert_eq!(w["create"], false, "{}", w["label"]); }
    }
}
