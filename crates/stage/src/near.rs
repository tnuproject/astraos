//! What the system around has a word of its own for.
use std::process::{Command, Stdio};

/// The language of the person, whether they count the hours to 24, and whether
/// they write the month first.
pub fn language() -> (String, bool, bool) {
    let l = std::env::var("ASTRA_LANG").ok().or_else(sys_locale::get_locale).unwrap_or("en".into()).replace('_', "-"); let mut p = l.split('-'); let lang = p.next().unwrap_or("en").to_lowercase(); let land = p.find(|p| p.len() == 2).unwrap_or("").to_uppercase();
    let lang = if tongue::LANGS.iter().any(|x| x.0 == lang) { lang } else { "en".into() }; (lang, !["US", "CA", "AU", "NZ", "IN", "PH", "EG", "SA"].contains(&land.as_str()), land == "US")
}
/// A path as it is from the root on, with "/" between its parts.
pub fn whole(p: &str) -> String { use lyra::kit::Says; std::path::absolute(p).map_or(p.into(), |p| p.says()) }

pub fn trash(p: &str) -> Result<(), String> { ::trash::delete(p).map_err(|e| e.to_string()) }
/// (A phone has its own way to do these three; here the stage itself answers.)
pub fn ask(_: u32, _: &str, _: &serde_json::Value) -> bool { false }
pub fn launch(_: &str, _: &[String]) -> bool { false }
pub fn live(_: Option<wire::Live>) {}
/// Whether the system shows what an app has to say. (Here the window does.)
pub fn note(_: &wire::Note) -> bool { false }

/// Opens an address, a file or a folder with the program that is for it.
pub fn open(what: &str) -> std::io::Result<()> {
    let web = ["https://", "http://", "mailto:"].iter().any(|p| what.starts_with(p)); if !web && !std::path::Path::new(what).exists() { return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "It is not there")); }
    let what = if cfg!(windows) && !web { what.replace('/', "\\") } else { what.to_string() };
    let mut c = Command::new(if cfg!(target_os = "macos") { "open" } else if cfg!(windows) { "explorer" } else { "xdg-open" }); c.arg(what).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()); c.env_remove(crate::CHILD); lyra::kit::quiet(&mut c); let mut k = c.spawn()?; std::thread::spawn(move || { let _ = k.wait(); }); Ok(())
}

/// The three lights of macOS, where windows of astraOS have theirs.
#[cfg(target_os = "macos")]
pub fn lights(w: &winit::window::Window) {
    use objc2_app_kit::{NSView, NSWindowButton}; use objc2_foundation::NSPoint; use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(RawWindowHandle::AppKit(h)) = w.window_handle().map(|h| h.as_raw()) else { return }; let v: &NSView = unsafe { h.ns_view.cast().as_ref() }; let Some(win) = v.window() else { return };
    let all = [NSWindowButton::CloseButton, NSWindowButton::MiniaturizeButton, NSWindowButton::ZoomButton].map(|b| win.standardWindowButton(b)); let Some(first) = &all[0] else { return }; let Some(bar) = (unsafe { first.superview().and_then(|v| v.superview()) }) else { return };
    let high = 52.0; let mut r = bar.frame(); let top = win.frame().size.height; if w.fullscreen().is_some() { return; } r.size.height = high; r.origin.y = top - high; bar.setFrame(r);
    for (i, b) in all.iter().enumerate() { if let Some(b) = b { let s = b.frame().size; b.setFrameOrigin(NSPoint::new(18.5 + 21.0 * i as f64, (high - s.height) / 2.0)); } }
}

/// The menus of the app in the bar of macOS.
#[cfg(target_os = "macos")]
pub mod bar {
    use muda::{accelerator::{Accelerator, Code, Modifiers}, CheckMenuItem, Menu, MenuItem, PredefinedMenuItem as P, Submenu};
    use tongue::{t, tf};
    /// Added to the number of a key that the window itself knows.
    pub const EDIT: &[(&str, &str, &str)] = &[("Undo", "z", "cmd+z"), ("Redo", "Z", "cmd+shift+z"), ("Cut", "x", "cmd+x"), ("Copy", "c", "cmd+c"), ("Paste", "v", "cmd+v"), ("Select All", "a", "cmd+a")];
    fn code(k: &str) -> Option<Code> {
        use Code::*; const L: [Code; 26] = [KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO, KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ]; const N: [Code; 10] = [Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9];
        let b = k.as_bytes(); Some(match k { "=" | "+" => Equal, "-" => Minus, "." => Period, "," => Comma, "/" => Slash, "enter" => Enter, "escape" => Escape, "backspace" => Backspace, "delete" => Delete, "space" => Space, "tab" => Tab, "up" => ArrowUp, "down" => ArrowDown, "left" => ArrowLeft, "right" => ArrowRight, _ if b.len() == 1 && b[0].is_ascii_lowercase() => L[(b[0] - b'a') as usize], _ if b.len() == 1 && b[0].is_ascii_digit() => N[(b[0] - b'0') as usize], _ => return None })
    }
    fn keys(s: &str) -> Option<Accelerator> { if s.is_empty() { return None; } let mut m = Modifiers::empty(); let mut c = None; for p in s.split('+') { match p { "cmd" | "ctrl" => m |= Modifiers::META, "shift" => m |= Modifiers::SHIFT, "alt" => m |= Modifiers::ALT, p => c = code(p) } } Some(Accelerator::new(m, c?)) }
    fn fill(s: &Submenu, l: &[ui::Item]) -> muda::Result<()> { for i in l { if i.line { s.append(&P::separator())?; } else if !i.kids.is_empty() { let k = Submenu::new(&i.title, !i.off); fill(&k, &i.kids)?; s.append(&k)?; } else if i.on { s.append(&CheckMenuItem::with_id(i.act, &i.title, !i.off, true, keys(&i.keys)))?; } else { s.append(&MenuItem::with_id(i.act, &i.title, !i.off, keys(&i.keys)))?; } } Ok(()) }
    pub fn make(name: &str, menus: &[wire::Menu]) -> muda::Result<Menu> {
        let m = Menu::new(); let a = Submenu::new(name, true); a.append_items(&[&P::about(Some(&tf("About {}", name)), Some(muda::AboutMetadata { name: Some(name.into()), version: Some(home::version().into()), copyright: Some(home::rights().into()), ..Default::default() })), &P::separator(), &P::hide(Some(&tf("Hide {}", name))), &P::hide_others(Some(&t("Hide Others"))), &P::show_all(Some(&t("Show All"))), &P::separator(), &MenuItem::with_id("quit", tf("Quit {}", name), true, keys("cmd+q"))])?; m.append(&a)?;
        for (n, x) in menus.iter().enumerate() { let s = Submenu::new(t(&x.title), true); fill(&s, &x.items)?; m.append(&s)?; if n == 0 { edit(&m)?; } } if menus.is_empty() { edit(&m)?; }
        let w = Submenu::new(t("Window"), true); w.append_items(&[&P::minimize(Some(&t("Minimise"))), &P::maximize(Some(&t("Zoom"))), &P::fullscreen(Some(&t("Full Screen")))])?; m.append(&w)?; Ok(m)
    }
    fn edit(m: &Menu) -> muda::Result<()> { let e = Submenu::new(t("Edit"), true); for (i, (n, _, k)) in EDIT.iter().enumerate() { if i == 2 { e.append(&P::separator())?; } e.append(&MenuItem::with_id(format!("edit:{k}"), t(n), true, keys(k)))?; } m.append(&e) }
}
/// Under X11 the keys are read with a small library that a few systems do not have.
#[cfg(target_os = "linux")]
pub fn keys_there() -> Result<(), String> { if std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty()) || std::env::var_os("WAYLAND_SOCKET").is_some() { return Ok(()); } let h = unsafe { libc::dlopen(c"libxkbcommon-x11.so.0".as_ptr(), libc::RTLD_LAZY) }; if h.is_null() { Err("The library libxkbcommon-x11 is missing. Install the package libxkbcommon-x11-0 (Debian, Ubuntu) or libxkbcommon-x11 (Fedora, Arch), and start Astra Code again.".into()) } else { Ok(()) } }
/// An app that cannot begin has no window to say so in. (Astra Code reads what
/// an app that it has started writes: there it is enough to write it.)
pub fn fault(name: &str, e: &str) {
    eprintln!("{e}"); use std::io::IsTerminal; if std::env::var_os("ASTRA_SCRIPT").is_some() || std::io::stderr().is_terminal() || std::env::var_os(crate::QUIET).is_some() { return; }
    #[cfg(target_os = "macos")] { let _ = Command::new("osascript").args(["-e", "on run a", "-e", "display alert (item 1 of a) message (item 2 of a)", "-e", "end run", name, e]).status(); }
    #[cfg(windows)] { #[link(name = "user32")] extern "system" { fn MessageBoxW(w: *mut std::ffi::c_void, text: *const u16, title: *const u16, kind: u32) -> i32; } let z = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>(); unsafe { MessageBoxW(std::ptr::null_mut(), z(e).as_ptr(), z(name).as_ptr(), 0x10); } }
    #[cfg(target_os = "linux")] for (p, a) in [("zenity", vec!["--error".to_string(), format!("--title={name}"), "--no-markup".into(), format!("--text={e}")]), ("kdialog", vec!["--title".into(), name.into(), "--error".into(), e.into()])] { if Command::new(p).args(a).stderr(Stdio::null()).status().is_ok() { return; } }
}

/// Reads a text aloud with the voice of the system we are on; asked again while it speaks, it is silent.
pub fn aloud(s: &str) {
    use std::{io::Write, process::{Child, Command, Stdio}, sync::Mutex}; static NOW: Mutex<Option<Child>> = Mutex::new(None);
    let mut now = NOW.lock().unwrap(); if let Some(mut c) = now.take() { let spoke = matches!(c.try_wait(), Ok(None)); let _ = c.kill(); let _ = c.wait(); if spoke { return; } }
    #[cfg(target_os = "macos")] let mut c = { let mut c = Command::new("say"); c.args(["-f", "-"]); c };
    #[cfg(target_os = "windows")] let mut c = { use std::os::windows::process::CommandExt; let mut c = Command::new("powershell"); c.args(["-NoProfile", "-Command", "[Console]::InputEncoding = [Text.Encoding]::UTF8; Add-Type -AssemblyName System.Speech; (New-Object System.Speech.Synthesis.SpeechSynthesizer).Speak([Console]::In.ReadToEnd())"]).creation_flags(0x0800_0000); c };
    #[cfg(not(any(target_os = "macos", target_os = "windows")))] let mut c = { let mut c = Command::new("spd-say"); c.args(["--wait", "--pipe-mode"]); c };
    if let Ok(mut k) = c.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() { if let Some(mut i) = k.stdin.take() { let s = s.to_string(); std::thread::spawn(move || { let _ = i.write_all(s.as_bytes()); let _ = i.write_all(b"\n"); }); } *now = Some(k); }
}
