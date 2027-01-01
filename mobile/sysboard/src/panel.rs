//! What lies over the home screen: control centre, search, all apps, the code, the power menu, Miria. All of it is
//! made of views, as on the desktop.
use crate::acts::{Acts, Msg};
use crate::host::{App, Note, Offer, Pack, Sys};
use gfx::{hex, white, Color, Rec, Rect};
use tongue::{t, tf};
use ui::kit::pane::card;
use ui::*;

/// Views on a part of the screen, moved by a finger: a press presses, a pull scrolls.
pub struct Pan { pub ui: Ui, pub acts: Acts, pub r: Rect, from: [f32; 2], last: [f32; 2], pub state: u8 }
impl Pan {
    /// (in the letters of astraOS, whoever asks for it: a link or a notice opens pages too)
    pub fn new(t: Theme) -> Pan { let _l = gfx::Letters::round(true); let mut ui = Ui::new(100.0, 100.0, t); ui.follows = true; Pan { ui, acts: Acts::default(), r: Rect::default(), from: [0.0; 2], last: [0.0; 2], state: 0 } }
    pub fn view(&mut self, r: Rect, fresh: bool, f: impl FnOnce(&mut Acts) -> View) { let mut a = Acts::default(); let v = f(&mut a); self.acts = a; if fresh { self.ui.root = None; } self.ui.resize(r.w, r.h, !fresh); self.ui.set(v); self.r = r; }
    pub fn down(&mut self, x: f32, y: f32) { self.from = [x, y]; self.last = [x, y]; self.state = 1; self.ui.down(x - self.r.x, y - self.r.y, 0, false); }
    /// True: the page does not want this pull (it is at its end, or cannot be scrolled), so it is meant for the panel.
    pub fn moved(&mut self, x: f32, y: f32) -> bool {
        let (px, py) = (x - self.r.x, y - self.r.y); match self.state {
            1 => { let (dx, dy) = (x - self.from[0], y - self.from[1]); if !self.ui.holds() && dx.hypot(dy) > 9.0 { self.ui.cancel(); self.ui.leave(); let side = dx.abs() > dy.abs(); let goes = if side { self.ui.wheel(px, py, 0.0001f32.copysign(-dx), 0.0, false) } else { self.ui.wheel(px, py, 0.0, 0.0001f32.copysign(-dy), false) }; self.state = if !goes { 3 } else if side { 4 } else { 2 }; self.last = [x, y]; return self.state == 3; } self.ui.moved(px, py); false }
            2 => { self.ui.wheel(px, py, 0.0, self.last[1] - y, false); self.last = [x, y]; false }
            // (a row that goes from side to side)
            4 => { self.ui.wheel(px, py, self.last[0] - x, 0.0, false); self.last = [x, y]; false } 3 => true, _ => false }
    }
    pub fn up(&mut self, x: f32, y: f32) { match self.state { 1 => { self.ui.up(x - self.r.x, y - self.r.y); self.ui.leave(); } 2 | 4 => self.ui.wheel_end(), _ => {} } self.state = 0; }
    pub fn cancel(&mut self) { self.ui.cancel(); self.ui.leave(); if matches!(self.state, 2 | 4) { self.ui.wheel_end(); } self.state = 0; }
    pub fn take(&mut self) -> Vec<Msg> { let mut m = vec![]; for o in std::mem::take(&mut self.ui.out) { if let Out::Event(e) = o { m.extend(self.acts.msg(e.act, e.val)); } } m }
    pub fn draw(&mut self, c: &mut Rec) { let r = self.r; c.with(|c| { c.shift(r.x, r.y); self.ui.draw(c, None); }); }
}

/// How wide a round tile of the control centre is, and the room between two.
const TILE: f32 = 74.5; const ROOM: f32 = 14.0;
/// Glass in the control centre: painted by the page as it opens (`Ui::open`).
fn lens(v: View, rad: f32) -> View { v.round(rad).glass(Glass::Thin) }
/// A round one inside of a tile, with its own colour when it is on.
fn knob(sym: &str, on: bool, c: Color, z: f32, act: u32) -> View { pile().size(z, z).round(z / 2.0).bg(if on { Fill::One(c.into()) } else { Fill::One(white(0.15).into()) }).key(("knob", sym)).press(1.1).light().tap(act).add(symbol(if on { format!("{sym}.fill") } else { sym.into() }, z * 0.44).col(if on { c.ink() } else { white(1.0) })) }
/// A round tile: on, it is white, and the sign has the colour.
fn round(sym: &str, on: bool, c: Color, act: u32) -> View { let v = lens(pile().size(TILE, TILE), TILE / 2.0).key(("round", sym)).press(1.07).light().tap(act).add(symbol(if on { format!("{sym}.fill") } else { sym.into() }, 31.0).col(if on { c } else { white(1.0) })); v.bg(white(if on { 0.94 } else { 0.0 })) }
fn pill(sym: &str, on: bool, c: Color, a: &str, b: &str, act: u32) -> View { let ink = |k: f32| if on { gfx::black(k) } else { white(k) }; lens(row().gap(10.0).fill_w().h(TILE).pad4(13.0, 0.0, 10.0, 0.0), TILE / 2.0).bg(white(if on { 0.94 } else { 0.0 })).key(("pill", a)).press(1.03).light().tap(act).add(pile().size(48.0, 48.0).round(24.0).bg(if on { Fill::One(c.into()) } else { Fill::One(white(0.15).into()) }).add(symbol(sym, 24.0).col(white(1.0)))).add(column().gap(1.0).fill_w().add(text(a, 14.5).weight(600).fits().col(ink(1.0))).add(text(b, 12.0).lines(1).col(ink(0.62)))) }
fn tall(sym: &str, v: f32, act: u32) -> View { lens(View::new(Kind::Slider { v, act, fat: true, up: true, symbol: sym.into(), marks: 0 }).w(TILE).fill_h(), 32.0).key(("tall", sym.split('-').next())) }
fn block(v: View) -> View { card(v).bg(white(0.11)).border(1.0, white(0.1)).round(32.0) }

/// The control centre: what the one of the desktop has, over the whole screen, in tiles of glass.
pub fn control(s: &Sys, h: f32, a: &mut Acts) -> View {
    let on = |a: &mut Acts, k: &'static str| a.on(Msg::Flip(k)); let gold = hex(0xffb800); let accent = hex(0xff0084); let violet = hex(0x7a5cff); let side = TILE * 2.0 + ROOM; let z = 58.0; let two = || row().gap(ROOM).align(Side::Fill).fill_w();
    let pair = |x: View, y: View| row().fill_w().spread(Spread::Between).add(x).add(y); let last = knob("bluetooth", s.bt, hex(0x2f8bf0), z, on(a, "bt")); let wifi = knob("wifi-high", s.wifi, accent, z, on(a, "wifi")); let plane = knob("airplane", s.plane, hex(0xff9f0a), z, on(a, "plane"));
    let net = column().gap(0.0).align(Side::Fill).spread(Spread::Between).fill(); let net = if s.cell_there { net.add(pair(plane, knob("cell-signal-full", s.cell && !s.plane, hex(0x32c75a), z, on(a, "cell")))).add(pair(wifi, last)) } else { net.add(pair(plane, wifi)).add(pair(last, knob("flower-lotus", s.petal, violet, z, on(a, "petal")))) };
    let music = { let (n, who, on) = s.music.as_ref().map_or((t("Not playing"), String::new(), false), |m| (m.0.clone(), m.1.clone(), m.2)); let k = |s: &str, z: f32, m: u32| pile().size(42.0, 42.0).round(21.0).bg(white(0.0)).press(1.14).light().tap(m).add(symbol(s, z).col(white(1.0))); column().gap(0.0).align(Side::Fill).spread(Spread::Between).fill().add(row().gap(10.0).fill_w().add(pile().size(46.0, 46.0).round(13.0).bg(white(0.16)).add(symbol("music-note.fill", 23.0).col(white(0.8)))).add(column().gap(0.0).fill_w().add(text(n, 13.5).weight(600).lines(2).col(white(1.0))).add_if(!who.is_empty(), || text(who, 12.0).lines(1).col(white(0.65))))).add(row().gap(0.0).fill_w().spread(Spread::Between).add(k("skip-back.fill", 22.0, a.on(Msg::Media("prev")))).add(k(if on { "pause.fill" } else { "play.fill" }, 30.0, a.on(Msg::Media("play")))).add(k("skip-forward.fill", 22.0, a.on(Msg::Media("next"))))) };
    let top = two().h(side).add(lens(card(net), 42.0).pad(16.0).w(side).key(("deck", "net"))).add(lens(card(music), 42.0).pad(16.0).w(side).key(("deck", "music")));
    let mid = two().h(side).add(column().gap(ROOM).align(Side::Fill).w(side).add(pair(round(if s.turn { "device-rotate" } else { "lock-key" }, !s.turn, hex(0xff3b30), on(a, "turn")).key("turn"), round(if s.dark { "moon-stars" } else { "sun" }, s.dark, violet, on(a, "dark")).key("dark"))).add(pill("moon.fill", s.focus, violet, &t("Focus"), &t(if s.focus { "On" } else { "Off" }), on(a, "focus"))))
        .add(row().gap(ROOM).align(Side::Fill).w(side).add(tall("sun.fill", s.light, a.num("light"))).add(tall(if s.volume < 0.01 { "speaker-x.fill" } else { "speaker-high.fill" }, s.volume, a.num("volume"))));
    let films = s.films(); let near = two().add(pill("flower-lotus.fill", s.petal, violet, "PetalDrop", &t(if s.petal { "Everyone nearby" } else { "Off" }), on(a, "petal")).w(side)).add(pill(if films { "stop.fill" } else { "record.fill" }, films, hex(0xff3b30), &t(if films { "Stop" } else { "Record" }), &t("Screen"), a.on(Msg::Go("record".into(), String::new()))).key("record").w(side));
    let mut k = vec![]; if s.torch_there { k.push(round("flashlight", s.torch, hex(0x2f8bf0), on(a, "torch"))); } k.push(round("timer", false, accent, a.on(Msg::Launch("clock".into())))); k.push(round("calculator", false, accent, a.on(Msg::Launch("calculator".into())))); k.push(round("camera", false, accent, a.on(Msg::Launch("camera".into())))); k.push(round("leaf", s.saver, hex(0x32c75a), on(a, "saver"))); k.push(round("sun-horizon", s.night, gold, on(a, "night"))); if s.nfc_there { k.push(round("contactless-payment", s.nfc, hex(0x2f8bf0), on(a, "nfc"))); } k.push(round("laptop", !s.computer.is_empty(), violet, a.on(Msg::Go("settings".into(), "myastra".into()))));
    let small = |sym: &str, act: u32| lens(pile().size(42.0, 42.0), 21.0).key(("small", sym)).press(1.1).light().tap(act).add(symbol(sym, 20.0).col(white(1.0)));
    let head = row().fill_w().pad4(6.0, 0.0, 0.0, 2.0).add(text(if s.wifi && !s.net.is_empty() { s.net.clone() } else { s.carrier.clone() }, 14.0).weight(600).col(white(0.9))).add(gap()).add(small("gear-six.fill", a.on(Msg::Go("page".into(), "settings".into())))).add(space(10.0)).add(small("power.bold", a.on(Msg::Go("power".into(), String::new()))));
    column().gap(ROOM).align(Side::Fill).fill_w().min_h(h).pad4(21.0, 54.0, 21.0, 30.0).add(head).add(top).add(mid).add(near).add(columns(4).gap(ROOM).fill_w().kids(k))
}
fn app_cell(p: &App, z: f32, a: &mut Acts) -> View { column().gap(6.0).align(Side::Center).fill_w().key(("a", &p.id)).press(0.9).tap(a.on(Msg::Launch(p.id.clone()))).add(app_icon(&p.icon, z)).add(text(p.name.clone(), 11.5).weight(500).lines(1).col(white(1.0)).center()) }
fn bar(words: &str, hint: String, a: &mut Acts) -> View { let mut f = field(words, hint, a.text(Msg::Find)).fill_w().focus(); if let Kind::Field { bare, size, done, .. } = &mut f.kind { *bare = true; *size = 16.0; *done = a.on(Msg::Enter); } row().gap(9.0).fill_w().h(46.0).pad4(15.0, 0.0, 12.0, 0.0).round(23.0).bg(white(0.16)).border(1.0, white(0.14)).key("bar").add(symbol("magnifying-glass.bold", 17.0).col(white(0.7))).add(f).add_if(!words.is_empty(), || symbol("x-circle.fill", 19.0).col(white(0.6)).press(0.8).tap(0)) }
fn found(p: &App, w: &str) -> bool { let n = p.name.to_lowercase(); n.starts_with(w) || n.split(' ').any(|x| x.starts_with(w)) || w.chars().count() > 2 && n.contains(w) }
/// Search: apps, files and the web, as Win+Space on the desktop.
pub fn search(words: &str, apps: &[App], files: &[[String; 4]], recent: &[String], h: f32, a: &mut Acts) -> View {
    let low = words.trim().to_lowercase(); let head = |s: &str| text(t(s), 13.0).weight(600).col(white(0.6)).pad4(6.0, 8.0, 0.0, 0.0).comes(); let block = |v: View| block(v).comes(); let mut c = column().gap(10.0).align(Side::Fill).fill_w().pad4(20.0, 58.0, 20.0, 30.0).add(bar(words, t("Search"), a).comes());
    let four = |v: Vec<&App>, a: &mut Acts| columns(4).gap(12.0).fill_w().kids(v.into_iter().map(|p| app_cell(p, 60.0, a)).collect::<Vec<_>>());
    if low.is_empty() { let mut v: Vec<&App> = recent.iter().rev().filter_map(|i| apps.iter().find(|p| p.id == *i)).take(4).collect(); for p in apps { if v.len() >= 8 { break; } if !v.iter().any(|q| q.id == p.id) { v.push(p); } } c = c.add(head("Suggestions")).add(block(four(v, a)).pad2(8.0, 16.0).fill_w()); }
    else {
        let v: Vec<&App> = apps.iter().filter(|p| found(p, &low)).take(8).collect(); if !v.is_empty() { c = c.add(head("Apps")).add(block(four(v, a)).pad2(8.0, 16.0).fill_w()); }
        let line = |sym: &str, one: &str, two: &str, act: u32| row().gap(12.0).fill_w().pad2(14.0, 9.0).min_h(54.0).press(0.98).tap(act).key(("l", one, two)).add(pile().size(36.0, 36.0).round(11.0).bg(white(0.14)).add(symbol(sym, 20.0).col(white(1.0)))).add(column().gap(0.0).fill_w().add(text(one, 14.5).weight(500).lines(1).col(white(1.0))).add_if(!two.is_empty(), || text(two, 12.0).col(white(0.6)).lines(1)));
        if !files.is_empty() { c = c.add(head("Files")).add(block(column().gap(0.0).align(Side::Fill).kids(files.iter().take(5).map(|f| line(&f[2], &f[0], &f[1], a.on(Msg::Go("file".into(), f[3].clone())))).collect::<Vec<_>>())).round(24.0).pad2(0.0, 5.0).fill_w()); }
        c = c.add(head("Web")).add(block(column().gap(0.0).align(Side::Fill).add(line("globe", words.trim(), &t("Search the web"), a.on(Msg::Go("web".into(), words.trim().into())))).add(line("sparkle.fill", words.trim(), &t("Ask Miria"), a.on(Msg::Miria(words.trim().into()))))).round(24.0).pad2(0.0, 5.0).fill_w());
    } scroll(c.min_h(h)).fill()
}
/// All apps by their names: the search of the App Gallery.
pub fn drawer(words: &str, apps: &[App], a: &mut Acts) -> View { let low = words.trim().to_lowercase(); let mut v: Vec<&App> = apps.iter().filter(|p| low.is_empty() || found(p, &low)).collect(); v.sort_by_key(|p| p.name.to_lowercase()); column().gap(14.0).align(Side::Fill).fill().pad4(20.0, 8.0, 20.0, 0.0).add(bar(words, t("Search apps"), a).comes()).add(scroll(columns(4).gap(18.0).fill_w().pad4(0.0, 8.0, 0.0, 50.0).kids(v.into_iter().map(|p| app_cell(p, 60.0, a).comes()).collect::<Vec<_>>())).fill()) }
/// The apps of a folder, or of a part of the gallery.
pub fn folder(name: &str, apps: &[&App], w: f32, a: &mut Acts) -> View { let g = columns(3).gap(16.0).fill_w().pad2(16.0, 20.0).kids(apps.iter().map(|p| app_cell(p, 62.0, a)).collect::<Vec<_>>()); column().gap(18.0).align(Side::Fill).fill_w().add(text(name, 28.0).weight(600).col(white(1.0)).center()).add(pile().size(w, w).round(40.0).bg(white(0.14)).border(1.0, white(0.16)).clip().add(scroll(g).size(w, w))) }
/// What an app may ask for, as people call it.
pub const ASKS: [(&str, &str, &str); 12] = [("network", "globe.fill", "The internet"), ("files", "folder.fill", "Your files"), ("photos", "image.fill", "Your photos"), ("microphone", "microphone.fill", "The microphone"), ("camera", "camera.fill", "The camera"), ("place", "map-pin.fill", "Your location"), ("people", "user.fill", "Your contacts"), ("days", "calendar-blank.fill", "Your calendar"), ("words", "chat-circle.fill", "Messages"), ("calls", "phone.fill", "Phone calls"), ("near", "bluetooth.bold", "Nearby devices"), ("notes", "bell.fill", "Notifications")];
/// An app is about to come: a sheet at the lower edge, as high as what it says.
pub fn pack(p: &Pack, a: &mut Acts) -> View { let out = a.on(Msg::Cancel); column().gap(0.0).align(Side::Fill).fill().add(pile().fill().tap(out)).add(asked(p, a).bg(hex(0x15151a)).round4([34.0, 34.0, 0.0, 0.0])) }
/// Something is to be shared, or opened with one of several apps; or one of many lines is to be chosen. What begins with = leaves the sheet open.
pub fn offer(o: &Offer, a: &mut Acts) -> View {
    let out = a.on(Msg::Cancel); let cell = |g: &(String, String, String), a: &mut Acts| column().gap(7.0).align(Side::Center).fill_w().key(("offer", &g.0)).press(0.9).tap(a.on(Msg::Go("offer".into(), g.0.clone()))).add(app_icon(&g.2, 60.0)).add(text(if g.2.starts_with("shape:") { g.1.clone() } else { t(&g.1) }, 12.0).weight(500).lines(2).col(white(0.95)).center());
    let line = |g: &(String, String, String), a: &mut Acts| row().gap(14.0).fill_w().h(54.0).pad2(18.0, 0.0).press(0.98).tap(a.on(Msg::Go("offer".into(), g.0.clone()))).key(("more", &g.0)).add(text(t(&g.1), 16.5).lines(1).col(white(0.95)).fill_w()).add(symbol(g.2.clone(), 21.0).col(white(0.9)));
    let head = row().gap(14.0).fill_w().add_if(!o.face.is_empty(), || app_icon(&o.face, 54.0)).add(column().gap(3.0).fill_w().align(Side::Start).add(text(crate::deep::t(&o.title), 19.0).weight(700).lines(2).col(white(1.0))).add_if(!o.text.is_empty(), || text(t(&o.text), 14.0).lines(2).col(white(0.62)))).add(pile().size(32.0, 32.0).round(16.0).bg(white(0.14)).tap(out).press(0.9).add(symbol("x.bold", 14.0).col(white(0.85))));
    let head = if o.knobs.is_empty() { head } else { column().gap(8.0).align(Side::Center).fill_w().add_if(!o.face.is_empty(), || app_icon(&o.face, 62.0)).add(text(crate::deep::t(&o.title), 20.0).weight(700).lines(4).lead(1.2).col(white(1.0)).center()).add_if(!o.text.is_empty(), || text(t(&o.text), 15.0).lines(9).lead(1.35).col(white(0.66)).center()) };
    let rows = o.goods.len().div_ceil(4).max(1) as f32; let grid = columns(4).gap(16.0).fill_w().kids(o.goods.iter().map(|g| cell(g, a)).collect::<Vec<_>>());
    let mut c = column().gap(20.0).align(Side::Fill).fill_w().pad4(22.0, 24.0, 22.0, 38.0).add(head).add_if(!o.goods.is_empty(), || scroll(grid).fill_w().h((rows * 102.0).min(330.0)));
    if !o.more.is_empty() { let n = o.more.len(); let mut l = column().gap(0.0).align(Side::Fill).fill_w().round(18.0).bg(white(0.09)).clip(); for (i, g) in o.more.iter().enumerate() { l = l.add(line(g, a)); if i + 1 < n { l = l.add(pile().fill_w().h(0.7).bg(white(0.12))); } } c = if n > 6 { c.add(scroll(l).fill_w().h(390.0)) } else { c.add(l) }; }
    // who it is, as the other side will see them; and the address, if they like
    if let [name, mail, pic] = &o.who[..] {
        let part = |l: View, one: &str, two: String, r: Option<View>| row().gap(14.0).fill_w().h(70.0).pad4(14.0, 0.0, 16.0, 0.0).add(pile().size(44.0, 44.0).add(l)).add(column().gap(2.0).fill_w().align(Side::Start).add(text(one, 16.5).weight(600).lines(1).col(white(1.0))).add(text(two, 13.5).lines(1).col(white(0.56)))).kids(r);
        let mut l = column().gap(0.0).align(Side::Fill).fill_w().round(22.0).bg(white(0.09)).clip().add(part(crate::mine::mug(name, pic, 44.0), name, t("Your name and your picture"), None));
        if let Some(on) = o.mail { l = l.add(pile().fill_w().h(0.7).bg(white(0.12))).add(part(symbol("envelope-simple.fill", 25.0).col(white(0.9)), mail, t("Your email address"), Some(toggle(on, a.on(Msg::Go("offer".into(), "=mail".into())))))); } c = c.add(l);
    }
    // a question: yes and no beside each other, more than two one below the other
    if !o.knobs.is_empty() { let v: Vec<View> = o.knobs.iter().map(|k| pile().fill_w().h(54.0).round(27.0).bg(if k.2 { Col::from(Tone::Bright) } else { white(0.13).into() }).press(0.97).light().tap(a.on(Msg::Go("offer".into(), k.0.clone()))).key(("knob", &k.0)).add(text(t(&k.1), 17.0).weight(600).lines(1).col(white(1.0)).center())).collect(); c = c.add(if v.len() == 2 { row().gap(12.0).fill_w().kids(v) } else { column().gap(10.0).align(Side::Fill).fill_w().kids(v) }); }
    column().gap(0.0).align(Side::Fill).fill().add(pile().fill().tap(out)).add(c.bg(hex(0x15151a)).round4([34.0, 34.0, 0.0, 0.0]))
}
fn asked(p: &Pack, a: &mut Acts) -> View {
    let knob = |words: &str, strong: bool, act: u32| pile().fill_w().h(54.0).round(27.0).bg(if strong { Col::from(Tone::Bright) } else { white(0.13).into() }).press(0.97).light().tap(act).key(("pack", words)).add(text(t(words), 17.0).weight(600).col(white(1.0)).center());
    let head = row().gap(16.0).fill_w().add(app_icon("shape:pack", 76.0)).add(column().gap(3.0).fill_w().align(Side::Start).add(text(&p.name, 22.0).weight(700).lines(2).col(white(1.0))).add_if(!p.by.is_empty(), || text(&p.by, 14.5).lines(1).col(white(0.62))).add(text(if p.had.is_empty() || p.had == p.version { tf("Version {}", &p.version) } else { format!("{} → {}", p.had, p.version) }, 14.5).lines(1).col(white(0.62))));
    let asks: Vec<View> = ASKS.iter().filter(|k| p.allow.iter().any(|x| x == k.0)).map(|k| row().gap(13.0).fill_w().h(42.0).add(symbol(k.1, 20.0).col(white(0.85)).size(24.0, 24.0)).add(text(t(k.2), 16.0).lines(1).col(white(0.92)).fill_w())).collect();
    let mut c = column().gap(18.0).align(Side::Fill).fill_w().pad4(24.0, 26.0, 24.0, 40.0).add(head).add_if(!p.about.is_empty(), || text(&p.about, 15.5).lines(3).lead(1.35).col(white(0.8)));
    if !p.wrong.is_empty() { return c.add(row().gap(12.0).fill_w().add(symbol("warning.fill", 22.0).col(hex(0xffc93c))).add(text(t(&p.wrong), 15.5).weight(500).lead(1.3).col(white(0.95)).fill_w())).add(knob("Close", false, a.on(Msg::Cancel))); }
    if !asks.is_empty() && p.state != "done" { c = c.add(column().gap(4.0).align(Side::Fill).fill_w().add(text(t("It can ask to use"), 13.5).weight(600).col(white(0.55))).kids(asks)); }
    if !p.market && p.state.is_empty() { c = c.add(text(t("This app is not from the Market and has not been reviewed."), 13.5).lead(1.3).col(white(0.55))); }
    match p.state.as_str() {
        "goes" => c.add(column().gap(12.0).align(Side::Fill).fill_w().h(54.0).spread(Spread::Center).add(progress(None).col(white(1.0)).fill_w())),
        "done" => c.add(knob("Open", true, a.on(Msg::Launch(p.id.clone())))).add(knob("Done", false, a.on(Msg::Cancel))),
        _ => c.add(knob(if p.had.is_empty() { "Install" } else { "Update" }, true, a.on(Msg::Go("pack".into(), "add".into())))).add(knob("Cancel", false, a.on(Msg::Cancel))),
    }
}
/// Help without the code: the numbers for it, the digits, and the green button. `bad`: the last one was none of them.
pub fn help(typed: &str, known: &[String], bad: bool, aid: bool, a: &mut Acts) -> View {
    let z = 76.0; let say = |x: &str| Msg::Go("sos".into(), x.into()); let info = a.on(say("aid"));
    let head = if typed.is_empty() { text(t("Emergency"), 30.0).weight(600).col(white(1.0)).center() } else { text(typed.to_string(), 36.0).weight(500).col(white(1.0)).center() };
    let under = text(t(if bad { "This number is not for emergencies." } else { "Only emergency numbers can be called." }), 14.0).col(if bad { hex(0xff8a80) } else { white(0.7) }).center();
    let mut quick = row().gap(10.0).spread(Spread::Center).fill_w(); for n in known.iter().take(3) { quick = quick.add(pile().h(38.0).pad2(20.0, 0.0).round(19.0).bg(hex(0xff3b30).with_a(0.9)).press(0.94).light().tap(a.on(say(n))).key(("q", n.clone())).add(text(n.clone(), 17.0).weight(600).col(white(1.0)))); }
    let mut c = column().gap(12.0).align(Side::Center).fill_w(); for r in ["123", "456", "789", "*0#"] { c = c.add(row().gap(24.0).kids(r.chars().map(|d| pile().size(z, z).round(z / 2.0).bg(white(0.17)).press(0.9).light().tap(a.on(say(&d.to_string()))).key(("d", d)).add(text(d.to_string(), 33.0).weight(400).col(white(1.0)).lead(1.05))).collect::<Vec<_>>())); }
    c = c.add(row().gap(24.0).add(pile().size(z, z).round(z / 2.0).press(0.88).tap(a.on(say("close"))).add(row().w(z + 22.0).spread(Spread::Center).add(text(t("Cancel"), 15.0).weight(500).fits().max_w(z + 22.0).col(white(1.0)).center()))).add(pile().size(z, z).round(z / 2.0).bg(hex(0x30d158)).press(0.9).light().tap(a.on(say("call"))).key("call").add(symbol("phone.fill", 32.0).col(white(1.0))))
        .add(if typed.is_empty() { pile().size(z, z) } else { pile().size(z, z).round(z / 2.0).press(0.88).tap(a.on(say("erase"))).key("erase").add(symbol("backspace.fill", 28.0).col(white(1.0))) }));
    column().gap(14.0).align(Side::Center).fill_w().add(pile().h(48.0).add(head)).add(under).add(quick).add(space(2.0)).add(c)
        .add_if(aid, || row().gap(9.0).align(Side::Center).spread(Spread::Center).h(46.0).pad2(20.0, 0.0).round(23.0).bg(white(0.15)).press(0.94).light().tap(info).key("aid").add(symbol("first-aid-kit.fill", 19.0).col(hex(0xff6a5e))).add(text(t("Emergency information"), 15.0).weight(600).col(white(1.0))))
}
/// What helpers should know about whom the phone belongs to.
pub fn aid(l: &[(String, String)], most: f32, a: &mut Acts) -> View {
    let back = a.on(Msg::Go("sos".into(), "aid".into())); let rows = l.iter().enumerate().map(|(i, (k, v))| column().gap(3.0).align(Side::Start).fill_w().pad2(18.0, 13.0).key(("aid", i)).add(text(t(k), 13.0).weight(600).col(white(0.6))).add(text(v.clone(), 18.0).weight(600).lines(6).lead(1.3).col(white(1.0)))).collect::<Vec<_>>();
    column().gap(16.0).align(Side::Center).fill_w().add(symbol("first-aid-kit.fill", 40.0).col(hex(0xff6a5e))).add(text(t("Emergency information"), 24.0).weight(650).col(white(1.0)).center())
        .add({ let l_ = column().gap(0.0).align(Side::Fill).fill_w().pad2(0.0, 6.0).kids(rows); (if l.len() > 5 || l.iter().any(|x| x.1.len() > 90) { scroll(l_).h(most) } else { l_ }).fill_w().round(26.0).clip().bg(white(0.13)) })
        .add(pile().h(50.0).pad2(34.0, 0.0).round(25.0).bg(white(0.17)).press(0.94).light().tap(back).key("back").add(text(t("Back"), 16.0).weight(600).col(white(1.0))))
}
/// An answer to a notice, written right here: what was said, and a field over the keyboard.
pub fn reply(n: &Note, ic: &str, words: &str, keys: f32, a: &mut Acts) -> View {
    let out = a.on(Msg::Cancel); let go = a.on(Msg::Go("reply".into(), "go".into())); let ready = !words.trim().is_empty(); let mut f = field(words, t("Message"), a.text(|x| Msg::Go("reply".into(), format!("w{x}")))).fill_w().focus().key("words"); if let Kind::Field { bare, size, done, .. } = &mut f.kind { *bare = true; *size = 16.5; *done = go; }
    let who = row().gap(12.0).fill_w().add(app_icon(if n.pic.is_empty() { ic } else { &n.pic }, 44.0).round(if n.pic.is_empty() { 0.0 } else { 22.0 }).clip()).add(column().gap(1.0).fill_w().align(Side::Start).add(text(n.title.clone(), 17.0).weight(650).lines(1).col(white(1.0))).add(text(n.text.clone(), 15.0).lines(4).lead(1.3).col(white(0.72))));
    let send = pile().size(38.0, 38.0).round(19.0).bg(if ready { Col::from(Tone::Bright) } else { white(0.16).into() }).press(0.88).tap(if ready { go } else { 0 }).key("send").add(symbol("arrow-up.bold", 19.0).col(white(if ready { 1.0 } else { 0.5 })));
    let c = column().gap(16.0).align(Side::Fill).fill_w().pad4(18.0, 20.0, 18.0, 14.0 + if keys > 1.0 { keys } else { 24.0 }).add(who).add(row().gap(8.0).fill_w().h(50.0).pad4(18.0, 0.0, 6.0, 0.0).round(25.0).bg(white(0.11)).add(f).add(send));
    column().gap(0.0).align(Side::Fill).fill().add(pile().fill().tap(out)).add(c.bg(hex(0x15151a)).round4([34.0, 34.0, 0.0, 0.0]))
}
/// The code: as many dots as there are digits, and the digits.
pub fn code(n: usize, long: usize, word: &str, helps: bool, a: &mut Acts) -> View {
    let dots = row().gap(20.0).spread(Spread::Center).fill_w().h(16.0).kids((0..long).map(|i| pile().size(13.0, 13.0).round(6.5).border(1.4, white(1.0)).bg(if i < n { white(1.0) } else { white(0.0) }).key(("dot", i)))); let z = 76.0;
    let key = |d: char, a: &mut Acts| { let l = match d { '2' => "A B C", '3' => "D E F", '4' => "G H I", '5' => "J K L", '6' => "M N O", '7' => "P Q R S", '8' => "T U V", '9' => "W X Y Z", _ => "" }; column().gap(0.0).align(Side::Center).spread(Spread::Center).size(z, z).round(z / 2.0).bg(white(0.17)).press(1.1).light().feels("light").tap(a.on(Msg::Digit(d))).key(("d", d)).add(text(d.to_string(), 33.0).weight(400).col(white(1.0)).lead(1.05)).add_if(!l.is_empty() || d == '1', || text(l, 9.5).weight(700).col(white(0.9)).lead(1.0)) };
    let mut c = column().gap(15.0).align(Side::Center).fill_w(); for r in ["123", "456", "789"] { c = c.add(row().gap(24.0).kids(r.chars().map(|d| key(d, a)).collect::<Vec<_>>())); } let sos = if helps { pile().size(z, z).round(z / 2.0).press(0.88).tap(a.on(Msg::Go("sos".into(), "open".into()))).key("sos").add(row().w(z + 22.0).spread(Spread::Center).add(text(t("Emergency"), 15.0).weight(500).fits().max_w(z + 22.0).col(white(1.0)).center())) } else { pile().size(z, z) };
    c = c.add(row().gap(24.0).add(sos).add(key('0', a)).add(if n == 0 && word.is_empty() { pile().size(z, z) } else { pile().size(z, z).round(z / 2.0).press(0.88).tap(a.on(if n > 0 { Msg::Erase } else { Msg::Cancel })).add(if n > 0 { symbol("backspace.fill", 28.0).col(white(1.0)) } else { row().w(z + 22.0).spread(Spread::Center).add(text(t("Cancel"), 15.0).weight(500).fits().max_w(z + 22.0).col(white(1.0)).center()) }) }));
    column().gap(22.0).align(Side::Center).fill_w().add(text(word, 18.0).weight(500).col(white(1.0)).center()).add(dots).add(space(6.0)).add(c)
}
