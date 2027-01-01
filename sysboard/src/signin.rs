//! astraID in the first meeting. Whoever comes in here, or makes an account,
//! has a computer that is activated next. Whoever does not goes on without
//! either, until they come in from Settings.
use crate::board::*;
use crate::lang::{t, tf};
use crate::pane::Acts;
use crate::setup::S;
use serde_json::{json, Value};
use ui::*;

/// Where one is: at the door, at the number of the second step, making an
/// account, at its words, at the way back with those words, or in.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum P { #[default] In, Code, New, Words, Back, Here }
#[derive(Clone, Debug, PartialEq)]
pub enum I { Go(P), Name(String), Mail(String), Word(String), Again(String), Code(String), Way(String), Other }
#[derive(Default)]
pub struct Id { pub at: P, name: String, mail: String, word: String, again: String, code: String, /// the recovery words: typed here, or those of a new account
    way: String, /// the number came by mail
    post: bool, said: String, wrong: String, pub busy: bool, /// which question an answer belongs to
    asked: u64, /// who is in, as `crates/link` keeps it (nobody: null)
    pub me: Value }
/// So many letters a password has at least.
const LEAST: usize = 8;

/// One question to the server, through our own program for it.
fn once(w: &Value) -> Result<Value, String> {
    use std::io::Write; use std::process::{Command, Stdio}; let none = || "astraID is not responding".to_string();
    let mut c = Command::new("/System/Core/astra-link").arg("--once").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().map_err(|_| none())?; if let Some(mut i) = c.stdin.take() { i.write_all(format!("{w}\n").as_bytes()).map_err(|_| none())?; }
    let o = c.wait_with_output().map_err(|_| none())?; let v: Value = serde_json::from_slice(&o.stdout).map_err(|_| none())?; if v["ok"] == true { Ok(v["with"].clone()) } else { Err(v["with"].as_str().unwrap_or("").into()) }
}
/// Without a server, for pictures and tests: the address says what happens.
fn demo(w: &Value) -> Result<Value, String> {
    let g = |k: &str| w[k].as_str().unwrap_or(""); let me = json!({ "name": if g("name").is_empty() { "Anna Rossi" } else { g("name") }, "mail": g("mail"), "id": "a1" });
    match g("do") { "new" => Ok(json!({ "me": me, "words": "K7QM-2XVD-9RTA-PW4H-6JNC-E3BF-T5LS-Y8CK" })), "enter" if g("mail").starts_with("two") && g("code").is_empty() => Err("code".into()), "enter" if g("word") == "wrong" => Err("The address or the password is not right".into()), "enter" => Ok(json!({ "me": me })), _ => Ok(Value::Null) }
}

impl Id {
    fn pair(&self) -> bool { self.word.chars().count() >= LEAST && self.word == self.again }
    /// Is there enough to go on?
    pub fn ok(&self) -> bool { let on = |s: &str| !s.trim().is_empty(); !self.busy && match self.at { P::In => on(&self.mail) && !self.word.is_empty(), P::Code => on(&self.code), P::New => on(&self.name) && on(&self.mail) && self.pair(), P::Back => on(&self.mail) && on(&self.way) && self.pair(), P::Words | P::Here => true } }
    pub fn go(&mut self, p: P) { self.at = p; self.busy = false; self.asked += 1; self.wrong.clear(); self.said.clear(); self.word.clear(); self.again.clear(); self.code.clear(); self.way.clear(); }
    pub fn set(&mut self, i: I) { match i { I::Go(p) => self.go(p), I::Name(s) => self.name = s, I::Mail(s) => self.mail = s, I::Word(s) => self.word = s, I::Again(s) => self.again = s, I::Code(s) => self.code = s, I::Way(s) => self.way = s, I::Other => { self.me = Value::Null; self.go(P::In); } } }
    /// What the server is asked from here.
    fn asks(&self, lang: &str) -> Value { json!({ "do": match self.at { P::New => "new", P::Back => "back", _ => "enter" }, "name": self.name.trim(), "mail": self.mail.trim(), "word": self.word, "code": self.code.trim(), "words": self.way, "lang": lang }) }
    /// The answer. true: somebody is in, and the setup can go on.
    fn heard(&mut self, r: Result<Value, String>) -> bool {
        self.busy = false; match (self.at, r) {
            (P::New, Ok(v)) => { self.me = v["me"].clone(); self.go(P::Words); self.way = v["words"].as_str().unwrap_or("").into(); }
            (P::Back, Ok(_)) => { self.go(P::In); self.said = t("Your password was changed. Sign in with the new one."); }
            (_, Ok(v)) => { self.me = v["me"].clone(); self.go(P::Here); return true; }
            (_, Err(e)) if e == "code" || e == "mail" => { self.post = e == "mail"; self.at = P::Code; self.wrong.clear(); }
            (_, Err(e)) => { self.wrong = if e == "device" { t("This computer was refused") } else { t(&e) }; self.code.clear(); }
        } false
    }
}

impl Board {
    /// "Continue" on this page.
    pub fn id_go(&mut self) {
        let Some(s) = &mut self.setup else { return }; let i = &mut s.id; if !i.ok() { return; } if i.at == P::Words { i.go(P::Here); return self.setup_do(S::Next); }
        i.busy = true; i.wrong.clear(); i.said.clear(); i.asked += 1; let (n, w) = (i.asked, i.asks(&self.conf.lang)); let (tx, demo_) = (self.host.tx.clone(), self.host.demo); self.stale = true;
        self.host.job(move || { let r = if demo_ { std::thread::sleep(std::time::Duration::from_millis(100)); demo(&w) } else { once(&w) }; let _ = tx.send((0, 28, Ok(match r { Ok(v) => json!({ "n": n, "ok": true, "with": v }), Err(e) => json!({ "n": n, "ok": false, "with": e }) }))); crate::wake(); });
    }
    pub fn id_said(&mut self, r: Result<Value, String>) {
        let (Some(s), Ok(mut v)) = (&mut self.setup, r) else { return }; if v["n"].as_u64() != Some(s.id.asked) || !s.id.busy { return; } self.stale = true; let w = v["with"].take();
        let r = if v["ok"] == true { Ok(w) } else { Err(w.as_str().unwrap_or("").to_string()) }; let on = s.id.heard(r); s.named(); if on { self.setup_do(S::Next); }
    }
    /// Somebody else will come in: whoever was in is out again, on the server too.
    pub fn id_other(&mut self) { let Some(s) = &mut self.setup else { return }; let me = std::mem::take(&mut s.id.me); s.id.set(I::Other); self.stale = true; if me.is_object() && !self.host.demo { self.host.job(move || { let _ = once(&json!({ "do": "leave", "me": me })); }); } }
}

/// Its page: title, what stands below it, the body, and the name of the button that goes on.
pub fn page(i: &Id, a: &mut Acts) -> (&'static str, String, String, View, String) {
    let set = |a: &mut Acts, m: I| a.on(Msg::Set(S::Id(m))); let one = |a: &mut Acts, v: &str, hint: &str, hide: bool, f: fn(String) -> Msg| { let mut x = field(v, t(hint), a.text(f)).fill_w(); if let Kind::Field { secret, .. } = &mut x.kind { *secret = hide; } x.key(hint.to_string()) };
    let mut c = column().gap(12.0).align(Side::Fill).w(380.0); let small = |s: String| text(s, 12.5).lead(1.45).col(Tone::Text2).center().fill_w(); let mut next = t("Continue"); let mut hint = String::new();
    if !i.said.is_empty() { c = c.add(text(i.said.clone(), 13.0).lead(1.4).center().fill_w().key("said")); }
    let (icon, title, sub) = match i.at {
        P::In => { next = t("Sign In"); c = c.add(one(a, &i.mail, "Mail address", false, |s| Msg::Set(S::Id(I::Mail(s)))).focus()).add(one(a, &i.word, "Password", true, |s| Msg::Set(S::Id(I::Word(s))))); ("user-circle.fill", t("Sign in with your astraID"), t("One account for your contacts, notes, photos and settings on all your devices. Everything is encrypted before it leaves this computer: only you can read it.")) }
        P::Code => { c = c.add({ let mut f = one(a, &i.code, "000000", false, |s| Msg::Set(S::Id(I::Code(s)))).focus(); if let Kind::Field { center, .. } = &mut f.kind { *center = true; } f }); ("shield-check.fill", t("Two-Step Verification"), if i.post { tf("A code was sent to {}.", i.mail.trim()) } else { t("Enter the 6-digit code from your authenticator app.") }) }
        P::New | P::Back => { let new = i.at == P::New; next = t(if new { "Create" } else { "Save" }); c = if new { c.add(one(a, &i.name, "Name", false, |s| Msg::Set(S::Id(I::Name(s)))).focus()).add(one(a, &i.mail, "Mail address", false, |s| Msg::Set(S::Id(I::Mail(s))))) } else { c.add(one(a, &i.mail, "Mail address", false, |s| Msg::Set(S::Id(I::Mail(s)))).focus()).add(one(a, &i.way, "XXXX XXXX XXXX XXXX …", false, |s| Msg::Set(S::Id(I::Way(s))))) }; c = c.add(one(a, &i.word, if new { "Password" } else { "New password" }, true, |s| Msg::Set(S::Id(I::Word(s))))).add(one(a, &i.again, "Confirm password", true, |s| Msg::Set(S::Id(I::Again(s)))));
            if !i.word.is_empty() && i.word.chars().count() < LEAST { hint = t("At least 8 characters."); } else if !i.again.is_empty() && i.word != i.again { hint = t("The two passwords are not the same."); }
            if new { ("user-circle.fill", t("Create an astraID"), t("One account for your contacts, notes, photos and settings on all your devices. Everything is encrypted before it leaves this computer: only you can read it.")) } else { ("key.fill", t("A new password"), t("The recovery words you saved when you created your astraID.")) } }
        P::Words => { next = t("I Have Saved These Words"); let w: Vec<&str> = i.way.split(['-', ' ']).filter(|w| !w.is_empty()).collect(); c = c.add(column().gap(8.0).align(Side::Center).fill_w().pad(18.0).round(10.0).bg(Tone::Card).border(1.0, Tone::Line).kids(w.chunks(4).map(|l| text(l.join("   "), 18.0).weight(600).center()))); ("key.fill", t("Save Your Recovery Words"), t("These words are the only way to recover your account if you forget your password. astra does not keep a copy of them.")) }
        P::Here => { c = c.align(Side::Center).add(symbol("check-circle.fill", 84.0).col(gfx::hex(0x30d158))).add(text(i.me["name"].as_str().unwrap_or("").to_string(), 19.0).weight(600).center()).add(small(i.me["mail"].as_str().unwrap_or("").into())).add(button(&t("Use another account"), Look::Plain, set(a, I::Other))); ("user-circle.fill", t("Sign in with your astraID"), t("You are signed in.")) }
    };
    let bad = if i.wrong.is_empty() { hint } else { i.wrong.clone() }; if !bad.is_empty() { c = c.add(text(bad, 12.5).lead(1.4).col(Tone::Alarm).center().fill_w().key("bad")); }
    if i.busy { c = c.add(row().fill_w().add(gap()).add(ring(None, 22.0)).add(gap()).key("busy")); }
    let mut body = column().gap(26.0).align(Side::Center).spread(Spread::Center).fill().add(c.key(("id", i.at as u32))); if i.at == P::In { body = body.add(row().gap(10.0).add(button(&t("Create an astraID…"), Look::Soft, set(a, I::Go(P::New)))).add(button(&t("Forgot your password?"), Look::Plain, set(a, I::Go(P::Back))))); } if matches!(i.at, P::In | P::New) { body = body.add(small(format!("{} {}", t("Your computer is activated as soon as you sign in."), t(LATER))).max_w(470.0)); }
    (icon, title, sub, body, next)
}
/// What it means to go on without.
pub const LATER: &str = "The Market and the other astra Services stay off until you sign in with your astraID, in Settings.";

#[cfg(test)]
mod tests {
    use super::*;
    fn board() -> Board { let mut b = Board::new(1280, 800, 1.0, Default::default(), true); b.start_setup(); b.host.sys.cable = true; b }
    /// What the server says comes from another thread.
    fn until(b: &mut Board, what: &str, f: impl Fn(&Board) -> bool) { let t = std::time::Instant::now(); while !f(b) { assert!(t.elapsed().as_secs() < 20, "{what}: {}", at(b)); std::thread::sleep(std::time::Duration::from_millis(5)); b.tick(1.0 / 60.0); } }
    fn at(b: &Board) -> String { b.setup.as_ref().unwrap().whereabouts() }
    fn go(b: &mut Board, page: &str) { for _ in 0..30 { if at(b) == page { return; } b.setup_do(S::Next); } panic!("{page}: {}", at(b)); }
    fn say(b: &mut Board, l: Vec<I>) { for i in l { b.setup_do(S::Id(i)); } }

    /// Whoever does not come in goes on, and nobody asks to activate the computer.
    #[test] fn without() {
        let mut b = board(); go(&mut b, "Id"); b.setup_do(S::Next); assert_eq!(at(&b), "Id", "nothing is written yet"); say(&mut b, vec![I::Mail("anna@prova.test".into()), I::Word("wrong".into())]); b.setup_do(S::Next); until(&mut b, "refused", |b| !b.setup.as_ref().unwrap().id.busy); assert_eq!(at(&b), "Id"); assert!(!b.setup.as_ref().unwrap().id.wrong.is_empty());
        b.setup_do(S::Skip); assert_eq!(at(&b), "Drivers"); assert!(b.setup.as_ref().unwrap().quiet(), "the server was not asked about this computer"); b.setup_do(S::Back); assert_eq!(at(&b), "Id"); b.setup_do(S::Back); assert_eq!(at(&b), "Wifi");
        // without a network neither page can do anything
        b.host.sys.cable = false; b.host.sys.net.clear(); b.setup_do(S::Skip); assert_eq!(at(&b), "Drivers"); b.setup_do(S::Back); assert_eq!(at(&b), "Wifi");
    }
    /// First one comes in, with the second step too, and then the computer is activated.
    #[test] fn with_an_account() {
        let mut b = board(); go(&mut b, "Id"); say(&mut b, vec![I::Mail("two@prova.test".into()), I::Word("una parola".into())]); b.setup_do(S::Next); until(&mut b, "the number", |b| b.setup.as_ref().unwrap().id.at == P::Code); assert!(b.setup.as_ref().unwrap().quiet());
        say(&mut b, vec![I::Code("123456".into())]); b.setup_do(S::Next); until(&mut b, "in", |b| at(b) == "Active"); assert!(!b.setup.as_ref().unwrap().quiet()); until(&mut b, "activated", |b| b.setup.as_ref().unwrap().active()); b.setup_do(S::Next); assert_eq!(at(&b), "Drivers");
        b.setup_do(S::Back); assert_eq!(at(&b), "Active"); b.setup_do(S::Back); assert!(at(&b) == "Id" && b.setup.as_ref().unwrap().id.at == P::Here); say(&mut b, vec![I::Other]); let i = &b.setup.as_ref().unwrap().id; assert!(i.me.is_null() && i.at == P::In);
    }
    /// The step before the last asks for the base: Debian if nobody says otherwise. Where there is only one it is left out.
    #[test] fn the_base() {
        let to = |b: &mut Board| { go(b, "Id"); b.setup_do(S::Skip); go(b, "Terms"); b.setup_do(S::Agree(true)); b.setup_do(S::Next); assert_eq!(at(b), "User"); for m in [S::Name("Anna Rossi".into()), S::Word("una parola".into()), S::Again("una parola".into())] { b.setup_do(m); } go(b, "Look"); };
        let mut b = board(); to(&mut b); until(&mut b, "what is known of the bases", |b| b.setup.as_ref().unwrap().core.is_some()); go(&mut b, "Base"); assert!(!b.setup.as_ref().unwrap().free()); b.setup_do(S::Base(true)); b.setup_do(S::Back); assert_eq!(at(&b), "Miria"); b.setup_do(S::Next); assert_eq!(at(&b), "Base"); assert!(b.setup.as_ref().unwrap().free()); b.setup_do(S::Next); assert_eq!(at(&b), "Making");
        let mut b = board(); to(&mut b); go(&mut b, "Miria"); b.core_says(serde_json::json!({ "runs": "linux" })); b.setup_do(S::Skip); assert_eq!(at(&b), "Making"); assert!(!b.setup.as_ref().unwrap().free());
    }
    /// Whoever chose FreeTNU is offered the restart by the desktop, and nobody else.
    #[test] fn the_base_waits() {
        let mut b = board(); let n = |b: &Board| b.notes.list.iter().filter(|e| e.n.id == crate::chores::READY).count();
        for (r, w, s) in [("linux", "linux", "new"), ("freetnu", "freetnu", "good"), ("linux", "freetnu", "bad"), ("linux", "freetnu", "good")] { b.core_waits(&serde_json::json!({ "runs": r, "want": w, "state": s })); } assert_eq!(n(&b), 0);
        b.core_waits(&serde_json::json!({ "runs": "linux", "want": "freetnu", "state": "asked" })); assert_eq!(n(&b), 1);
    }
    /// A new account shows its words before anything else.
    #[test] fn with_a_new_one() {
        let mut b = board(); go(&mut b, "Id"); say(&mut b, vec![I::Go(P::New), I::Name("Bea Verdi".into()), I::Mail("bea@prova.test".into()), I::Word("corta".into()), I::Again("corta".into())]); assert!(!b.setup.as_ref().unwrap().id.ok()); say(&mut b, vec![I::Word("una parola".into())]); assert!(!b.setup.as_ref().unwrap().id.ok()); say(&mut b, vec![I::Again("una parola".into())]);
        b.setup_do(S::Next); until(&mut b, "the words", |b| b.setup.as_ref().unwrap().id.at == P::Words); assert!(!b.setup.as_ref().unwrap().id.way.is_empty()); b.setup_do(S::Back); assert_eq!(b.setup.as_ref().unwrap().id.at, P::Words, "they are shown once"); b.setup_do(S::Next); assert_eq!(at(&b), "Active"); assert!(b.setup.as_ref().unwrap().id.way.is_empty()); assert_eq!(b.setup.as_ref().unwrap().called(), ("Bea Verdi", "beaverdi"));
    }
}
