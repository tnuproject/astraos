//! Lyra, the language of the apps of astraOS. An app says what its windows
//! show; when something changes that it depends on, they show it.
pub mod bridge;
pub mod comp;
pub mod kit;
pub mod letters;
pub mod lint;
pub mod maker;
pub mod media;
pub mod parse;
pub mod phone;
pub mod run;
pub mod system;
#[cfg(unix)]
pub mod term;
#[cfg(not(unix))]
pub mod term { //! There are no terminals here.
    use crate::vm::{Res, Vm, A, V};
    pub fn view(_: &V, _: f32, _: u32, _: u32) -> Option<ui::View> { None }
    pub fn start(_: &mut Vm, _: &mut A) -> Res { Err("no terminal can be opened".into()) }
}
pub mod view;
pub mod vm;

/// One name of the language, for the reference and for whoever writes code.
pub struct Word { pub name: String, /// as it is written, with what it takes
    pub form: String, pub about: String, pub part: String }
pub fn words() -> Vec<Word> {
    let mut part = String::new(); let mut v = vec![]; for l in ui::code::WORDS.lines() { if let Some(p) = l.strip_prefix("# ") { part = p.into(); continue; } let Some((form, about)) = l.split_once('\t') else { continue }; let name = form.split(|c: char| !(c.is_alphanumeric() || c == '.' || c == '_' || c == '$')).next().unwrap_or("").to_string(); v.push(Word { name, form: form.into(), about: about.into(), part: part.clone() }); } v
}
