//! What is pressed in a panel becomes a message for the phone.
use ui::Val;

#[derive(Clone, PartialEq, Debug)]
pub enum Msg {
    Launch(String), Flip(&'static str), Num(&'static str, f64), Media(&'static str), Find(String), Enter, Go(String, String),
    OpenNote(u32), DropNote(u32), ClearNotes, Digit(char), Erase, Cancel, PowerOff, Restart, Lock, Torch, Page(u8), Miria(String), Shop(String), Setup(crate::setup::S),
}
pub enum H { M(Msg), N(&'static str), S(fn(String) -> Msg) }
#[derive(Default)]
pub struct Acts(pub Vec<H>);
impl Acts {
    fn put(&mut self, h: H) -> u32 { self.0.push(h); self.0.len() as u32 }
    pub fn on(&mut self, m: Msg) -> u32 { self.put(H::M(m)) }
    pub fn num(&mut self, k: &'static str) -> u32 { self.put(H::N(k)) }
    pub fn text(&mut self, f: fn(String) -> Msg) -> u32 { self.put(H::S(f)) }
    pub fn msg(&self, act: u32, v: Val) -> Option<Msg> { Some(match (self.0.get((act as usize).checked_sub(1)?)?, v) { (H::M(m), _) => m.clone(), (H::N(k), Val::Num(n)) => Msg::Num(k, n), (H::S(f), Val::Str(s)) => f(s), _ => return None }) }
}
