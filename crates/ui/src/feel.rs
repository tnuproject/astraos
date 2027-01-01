//! What is felt under the finger. Whatever is drawn says what happens at the finger; who has the motor asks for it after every touch
//! and every picture, and gives only the strongest: two strokes at once are felt as a rattle.
use std::cell::Cell;

/// From the faintest to the strongest. `select`: something passes by under the finger (a wheel, a page). `soft`: something lands.
/// `light`: a button. `medium`: something is switched, opened, let go. `rigid`: it goes no further. `heavy`: it was held, and comes up.
pub const KINDS: [&str; 9] = ["select", "soft", "light", "medium", "rigid", "heavy", "success", "warning", "error"];
thread_local! { static FELT: Cell<u8> = const { Cell::new(0) }; static MOTOR: Cell<bool> = const { Cell::new(false) }; }

/// It happens now. Only on phones: nothing else has a motor.
pub fn feel(k: &str) { if !hand() { return; } let n = KINDS.iter().position(|x| *x == k).map_or(0, |i| i as u8 + 1); FELT.with(|f| f.set(f.get().max(n))); }
/// This thread draws for a phone although its controls are those of the desktop itself (SysBoard).
pub fn here() { MOTOR.with(|m| m.set(true)); }
/// Is this a phone? (Its controls, or those of SysBoard.)
pub fn hand() -> bool { crate::kit::phone() || MOTOR.with(|m| m.get()) }
/// What has come together since one asked last.
pub fn felt() -> Option<&'static str> { let n = FELT.with(|f| f.replace(0)); KINDS.get((n as usize).wrapping_sub(1)).copied() }
/// Words used before there were more of them.
pub fn named(s: &str) -> &'static str { match s { "" => "select", "strong" => "medium", s => KINDS.iter().find(|k| **k == s).unwrap_or(&"select") } }

#[cfg(test)] #[test] fn only_the_strongest() {
    crate::kit::for_phones(true); felt(); feel("select"); feel("heavy"); feel("light"); assert_eq!(felt(), Some("heavy")); assert_eq!(felt(), None); feel("nothing of ours"); assert_eq!(felt(), None);
    crate::kit::for_phones(false); feel("heavy"); assert_eq!(felt(), None); assert_eq!((named(""), named("strong"), named("rigid"), named("?")), ("select", "medium", "rigid", "select"));
}
