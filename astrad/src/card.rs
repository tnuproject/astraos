//! The kernel's driver for the graphics card: whether it stays. Our init leaves
//! one out after whose first start nobody was seen at the screen (crates/init/src/one.rs).
use crate::log;
use serde_json::{json, Value};
use std::path::Path;

/// What the system remembers of the driver, each with the name of the kernel: `trying` until somebody
/// has worked at the screen, then `good`; `again` when nobody did: one start without it, then one more
/// try; with `bad` the next start goes without it.
pub const STATE: &str = "/var/lib/gfx";
/// This start went without the drivers of graphics cards.
const BASIC: &str = "/run/astra-graphics-basic";
fn text(p: &Path) -> String { std::fs::read_to_string(p).unwrap_or_default().trim().to_string() }
fn kernel() -> String { text("/proc/sys/kernel/osrelease".as_ref()) }
fn sync() { unsafe { libc::sync(); } }

/// The desktop has seen how pictures appear.
pub fn said(d: &Path, good: bool) -> Result<Value, String> { said_of(d, good, &kernel()) }
fn said_of(d: &Path, good: bool, k: &str) -> Result<Value, String> {
    let is = |f: &str| text(&d.join(f)) == k; if k.is_empty() || !is("trying") && (good || !is("good")) { return Ok(Value::Null); } let (yes, no) = if good { ("good", ["trying", "bad"]) } else { ("bad", ["trying", "good"]) };
    std::fs::write(d.join(yes), format!("{k}\n")).map_err(|e| e.to_string())?; for f in no { let _ = std::fs::remove_file(d.join(f)); } sync(); log(if good { "graphics: the driver of the card is good" } else { "graphics: pictures do not appear; the next start goes without the driver of the card" }); Ok(Value::Null)
}
/// The driver, when it was left out: then it can be tried once more.
pub fn look() -> Value { if Path::new(BASIC).exists() && given_up(STATE.as_ref(), &kernel()) { json!({ "name": GIVEN_UP, "on": false, "runs": false, "failed": true }) } else { Value::Null } }
const GIVEN_UP: &str = "driver";
fn given_up(d: &Path, k: &str) -> bool { !k.is_empty() && ["bad", "trying", "again"].iter().any(|f| text(&d.join(f)) == k) }
/// Somebody has done something that nobody does without seeing the screen: an account was made, a password was right.
pub fn seen() { let _ = said(STATE.as_ref(), true); let _ = std::fs::create_dir_all("/run/astra"); let _ = std::fs::write(ground::other::SEEN, ""); }
/// Try it at the next start, or no more. What was remembered of an earlier try is forgotten.
pub fn want(on: bool) -> Result<Value, String> {
    let d = Path::new(STATE); std::fs::create_dir_all(d).map_err(|e| e.to_string())?; for f in ["bad", "trying", "again", "tries", "good"] { let _ = std::fs::remove_file(d.join(f)); } if !on { std::fs::write(d.join("bad"), kernel() + "\n").map_err(|e| e.to_string())?; } sync(); log(&format!("graphics: the driver {}", if on { "is tried at the next start" } else { "stays off" })); Ok(look())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn a_driver_that_was_left_off_can_be_tried_again() {
        let d = std::env::temp_dir().join(format!("astra-card-off-{}", std::process::id())); let _ = std::fs::create_dir_all(&d); assert!(!given_up(&d, "0.7.0")); std::fs::write(d.join("trying"), "0.7.0\n").unwrap(); assert!(given_up(&d, "0.7.0") && !given_up(&d, "0.7.1") && !given_up(&d, "")); let _ = std::fs::remove_dir_all(&d);
    }
    #[test] fn what_the_screen_showed_is_remembered_for_this_kernel() {
        let d = std::env::temp_dir().join(format!("astra-card-{}", std::process::id())); let _ = std::fs::create_dir_all(&d); let has = |f: &str| text(&d.join(f)); let put = |f: &str, k: &str| std::fs::write(d.join(f), k).unwrap();
        // nothing on trial: nothing to say
        said_of(&d, true, "0.5.21").unwrap(); said_of(&d, false, "0.5.21").unwrap(); assert!(has("good").is_empty() && has("bad").is_empty());
        put("trying", "0.5.21\n"); said_of(&d, true, "0.5.21").unwrap(); assert_eq!((has("good").as_str(), has("trying").as_str()), ("0.5.21", "")); said_of(&d, false, "0.5.21").unwrap(); assert_eq!((has("bad").as_str(), has("good").as_str()), ("0.5.21", ""));
        // of another kernel
        put("trying", "0.5.20\n"); said_of(&d, true, "0.5.22").unwrap(); assert_eq!(has("trying"), "0.5.20"); let _ = std::fs::remove_dir_all(&d);
    }
}
