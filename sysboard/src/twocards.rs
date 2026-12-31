//! Laptops with two graphics cards. The panel hangs on one of them, which is the
//! one that the firmware used; but the driver of the other may say that it has a
//! panel too (the firmware hands the same description to both). A desktop drawn
//! there is seen by nobody: the screen stays black.
use std::path::{Path, PathBuf};

fn root() -> &'static Path { Path::new("/sys") }
fn text(p: PathBuf) -> String { std::fs::read_to_string(p).map(|s| s.trim().to_string()).unwrap_or_default() }
fn names(p: PathBuf) -> Vec<String> { let mut v: Vec<String> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect(); v.sort(); v }
fn number(n: &str, of: &str) -> Option<u32> { n.strip_prefix(of)?.parse().ok() }

/// The card that the firmware used, by its place on the bus.
fn boot(s: &Path) -> Option<String> { let d = s.join("bus/pci/devices"); names(d.clone()).into_iter().find(|n| text(d.join(n).join("boot_vga")) == "1") }
/// The number of its device in /dev/dri, if the driver is there already.
fn card(s: &Path, pci: &str, of: &str) -> Option<u32> { names(s.join("bus/pci/devices").join(pci).join("drm")).iter().find_map(|n| number(n, of)) }
/// Whether somebody is on a socket for a panel that is built in.
fn panel(s: &Path, card: u32) -> bool { names(s.join("class/drm")).iter().any(|n| n.strip_prefix(&format!("card{card}-")).is_some_and(|c| ["eDP", "LVDS", "DSI"].iter().any(|k| c.starts_with(k))) && text(s.join("class/drm").join(n).join("status")) == "connected") }
fn order_in(s: &Path) -> Vec<u32> { let first = boot(s).and_then(|b| card(s, &b, "card")); first.into_iter().chain((0..8).filter(|i| Some(*i) != first)).collect() }
fn phantom_in(s: &Path, n: u32) -> bool { boot(s).and_then(|b| card(s, &b, "card")).is_some_and(|b| b != n && panel(s, b)) }
fn due_in(s: &Path) -> bool { boot(s).is_some_and(|b| s.join("bus/pci/devices").join(&b).join("driver").exists() && card(s, &b, "card").is_none()) }

/// In which order the cards are asked for a screen: that of the firmware first.
pub fn order() -> Vec<u32> { order_in(root()) }
/// The panel that this card tells of is that of the other one.
pub fn phantom(n: u32) -> bool { phantom_in(root(), n) }
/// The driver of the firmware's card has begun, but there is no screen of it yet.
pub fn due() -> bool { due_in(root()) }
/// Which number an open card has.
pub fn number_of(fd: i32) -> Option<u32> { let mut s: libc::stat = unsafe { std::mem::zeroed() }; (unsafe { libc::fstat(fd, &mut s) } == 0 && libc::major(s.st_rdev) as u32 == 226).then(|| libc::minor(s.st_rdev) as u32) }
/// Where programs reach the card whose screen this is.
pub fn render(fd: i32) -> PathBuf { let n = number_of(fd).and_then(|n| names(root().join(format!("class/drm/card{n}/device/drm"))).iter().find_map(|x| number(x, "renderD"))).unwrap_or(128); PathBuf::from(format!("/dev/dri/renderD{n}")) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn the_panel_is_on_the_card_of_the_firmware() {
        let s = std::env::temp_dir().join(format!("two-{}", std::process::id())); let _ = std::fs::remove_dir_all(&s); let put = |p: &str, t: &str| { let p = s.join(p); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, t).unwrap(); };
        // Intel, whose screen everybody sees, and an NVIDIA card whose driver was faster
        put("bus/pci/devices/0000:00:02.0/boot_vga", "1\n"); put("bus/pci/devices/0000:01:00.0/boot_vga", "0\n"); put("bus/pci/devices/0000:01:00.0/drm/card0/dev", ""); put("class/drm/card0-LVDS-1/status", "connected\n"); put("bus/pci/devices/0000:00:02.0/driver/bind", "");
        assert!(due_in(&s) && !phantom_in(&s, 0)); assert_eq!(order_in(&s)[..2], [0, 1]);
        put("bus/pci/devices/0000:00:02.0/drm/card1/dev", ""); put("bus/pci/devices/0000:00:02.0/drm/renderD129/dev", ""); put("class/drm/card1-eDP-1/status", "connected\n"); put("class/drm/card1-HDMI-A-1/status", "disconnected\n");
        assert!(!due_in(&s) && phantom_in(&s, 0) && !phantom_in(&s, 1)); assert_eq!(order_in(&s)[..3], [1, 0, 2]); assert_eq!(card(&s, "0000:00:02.0", "renderD"), Some(129));
        // the lid's panel is on the other one: then it is real
        put("class/drm/card1-eDP-1/status", "disconnected\n"); assert!(!phantom_in(&s, 0)); let _ = std::fs::remove_dir_all(&s);
    }
}
