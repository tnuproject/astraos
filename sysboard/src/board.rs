//! SysBoard: the windows, and everything around them.
use crate::apps::Apps;
use crate::conf::{Conf, Shade};
use crate::host::Host;
use crate::lang::{self, t, tf};
use crate::pane::{Acts, Pane};
use crate::win::*;
use gfx::{black, hex, rect, white, Color, Image, Rec, Rect, Region, Renderer};
use std::sync::Arc;
use sysanim::{Anim, Motion, Spring};
use ui::{Item, Key, Out, Theme, Val};
use wire::{Spec, ToApp};

#[derive(Clone, Debug, PartialEq)]
pub enum Msg {
    None, Open(String), /// a program, and what it is to do
    Start(String, String), OpenFile(String), Url(String), Panel(P), CloseAll, Wifi(bool), Bt(bool), Vol(f64), Bright(f64), Mute, Dark(bool), Focus(bool), Night(bool), Saver(bool), Awake(bool), Page(u8), Join(String), JoinText(String), JoinGo, BtDev(String), BtSaid(bool), Out(String),
    Power(&'static str), Lock, About, Win(u32, W), Fit(u32, Fit), NoteTap(u64), NoteClose(u64), NoteDo(u64, u32), NoteClear, NoteGroup(String), Command(u32, u32), Pin(String, bool), Quit(String), Kill(String), Hide(String), /// one more window of a program that runs
    Again(String, Option<usize>), Tray(u64),
    Spot(crate::spot::S), Pad(crate::pad::A), Lok(crate::lock::L), Set(crate::setup::S), Miria(crate::miria::M), Shot(crate::shot::C), Media(&'static str), Ask(String), Cal(i32), Space(i32), Settings(String), Conf(String, serde_json::Value), /// another keyboard; "next" and "plain"
    Keys(String), Yes(u32, u32), Or(u32, u32), /// a question of a program that is not ours
    Bus(u32, bool), Rights(crate::rights::R), Cast(crate::cast::C), StandOff(u32), Near(crate::near::N), Off(crate::off::O), Drop(crate::petal::D), Desk(crate::desk::D),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum P { Control, Notes, Spot, Pad, Mission, Miria, Petal }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum W { Close, Min, Zoom, Full, Left, Right, Front, Above }
/// What the key for commands is called.
pub const CTRL: &str = "Ctrl";
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MenuFor { Shell, Win(u32, u32), App(u32) }
#[cfg(test)] impl MenuFor { pub const ANY: MenuFor = MenuFor::Shell; }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Grab { None, Move { id: u32, dx: f32, dy: f32, from: [f32; 2], on: bool }, Size { id: u32, edge: u8, r: Rect, from: [f32; 2] }, In(u32), Lights(u32, u8), Dock(usize, [f32; 2]), Item, Top(Z), Shot, Desk }
/// The parts that lie over the windows, from the top down.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Z { Off, Setup, Lock, Menu, Spot, Control, Petal, Notes, Miria, Toast, Shot, Pad, About, Widgets, Desk, Fold }
pub enum In { Move(f32, f32), Button(u8, bool), Wheel(f32, f32, bool), WheelEnd, Key(Key, bool), Swipe(u8, f32, f32, bool) }

pub struct Board {
    /// programs drew on the screen itself since our picture was made; and what of it is new that nobody was told
    owed: bool, pub missed: Region,
    pub stands: Vec<crate::stand::Stand>, pub w: f32, pub h: f32, pub scale: f32, pub screen: Arc<Image>, /// the screens beside this one, and all that are plugged in (for the settings)
    pub sides: Vec<crate::heads::Side>, pub plugs: serde_json::Value, pub plugs_new: bool, pub tint_new: bool, /// a screen of its own beside that of the laptop
    pub outer: bool, rend: Renderer, pub conf: Conf, pub theme: Theme, pub host: Host, pub apps: Apps, pub now: f64, pub time: lang::Time,
    pub wall: Arc<Image>, pub wall_old: Option<(Arc<Image>, Anim)>, wall_name: String, /// one that is still being made, and whether it takes the place of another
    wall_fine: Option<(std::sync::mpsc::Receiver<Arc<Image>>, bool)>, pub veil: Anim, pub rest: crate::rest::Rest,
    pub wins: Vec<Win>, pub ids: u32, pub mouse: [f32; 2], pub grab: Grab, pub super_down: Option<bool>, pub mods: [bool; 4],
    /// the screen on which the next one is to be fitted
    pub aside: crate::aside::Aside, pub snap_on: Option<(f32, f32)>, pub snap: Option<(Rect, Fit)>, pub turns: u64, pub dict: crate::dictate::Dictate, pub pen: crate::pen::Pen, pub ghost: Motion<4>, pub ghost_a: Anim, pub space: i32, pub spaces: i32, pub space_x: Anim, pub mission: Anim, pub mission_on: bool, /// only the windows of this app
    pub mission_app: Option<String>, pub swipe: Option<(f32, f32)>,
    pub dock: crate::dock::Dock, pub bar: crate::bar::Bar, pub menu: crate::menu::Menus, pub control: Pane, pub page: u8, pub ask_pass: Option<(String, String, bool)>, /// the network that was joined last, and why it did not work
    pub join: (String, String), pub notes: crate::notes::Notes, pub spot: crate::spot::Spot, pub pad: crate::pad::Pad, pub lock: crate::lock::Lock, pub setup: Option<crate::setup::Setup>, pub miria: crate::miria::Miria, pub shot: crate::shot::Shot, pub osd: crate::notes::Osd, pub switcher: crate::pad::Switcher, pub widgets: crate::widgets::Widgets, pub about: Pane,
    pub foreign: bool, pub bared: Vec<u32>, pub cornered: f32, pub dues: crate::due::Dues, /// the window that was asked to close last, or whose own button was pressed, and when; programs whose last window went that way
    pub shutting: (u32, f64), /// who sees the screen now, and who asks for it
    pub cast: (Vec<crate::cast::Cast>, Option<crate::cast::Ask>), pub shuts: Vec<(String, f64)>, pub chores: crate::chores::Chores, pub clients: crate::clients::Clients, pub link: crate::link::Link, pub hand: crate::hand::Hand, /// HDR is wanted (on trial, or because the settings say so), and the light that the screen has
    pub hdr: bool, pub lamp: Option<crate::hdr::Lamp>, pub near: crate::near::Near, pub petal: crate::petal::Drops, pub off: crate::off::Off, pub finger: crate::finger::Finger, pub pulled: Option<(std::sync::Arc<gfx::Image>, f32, f32)>, pub parts: crate::parts::Parts, pub stale: bool, pub item: Option<(String, Motion<4>, Option<Arc<Image>>)>, pub clip: String, pub desk: crate::desk::Desk, pub fold: crate::fold::Fold, pub eyes: crate::eyes::Eyes, pub usage: crate::usage::Usage, pub stays: crate::stay::Stays, pub held: [f32; 2], pub idle: f32, pub dozed: bool, pub saver: crate::saver::Saver, /// how bright the wallpaper is
    pub wall_lum: f32, pub quit: bool, pub agenda: crate::agenda::Agenda, pub cursor: ui::Cursor, pub power: Option<(&'static str, f32)>, pub night: Anim, pub dirty: bool, /// programs have drawn, and nothing else has changed
    pub wet: bool, last: gfx::List, /// somebody has signed in since the start
    begun: bool, pub drawn: i64, /// what is still to be done to a program, and when
    pub puts: Vec<(f64, WayOut)>, /// the program that waits for an emoji
    pub sign_for: Option<(u32, u32)>, pub ways: Vec<crate::board::WayOut>, pub said: Vec<String>, pub wall_soft: Arc<Image>, pub wall_top: f32, pub dialog: Option<crate::control::Dialog>, pub modes: Vec<Mode>, pub display: Option<serde_json::Value>, /// a resolution on trial goes back by itself then (a screen that shows nothing has no buttons)
    pub mode_try: f64, /// what astrad says about the activation
    pub device: serde_json::Value, pub clips: Vec<String>, pub tip: Option<(String, Rect, Anim)>, /// what is dragged is over a window of others, or was
    pub carried: bool,
}
/// A size the screen can have.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Mode { pub w: i32, pub h: i32, pub hz: u32, pub on: bool }
/// For programs that speak Wayland.
#[derive(Clone, Debug, PartialEq)]
pub enum WayOut { Active(u32, bool), Size(u32, i32, i32, Fit), Close(u32), Kill(u32), Pointer(u32, f32, f32), Leave, Button(u8, bool), Wheel(f32, f32, bool), /// somewhere on the desktop
    Press, /// files of ours go over the windows of others, and are let go there (or somewhere else)
    Carry(String), CarryAt, CarryEnd(bool), Clip(String), /// what was copied goes into the program in front
    Paste, /// words for the place where one writes; that is over; what was copied is there again
    Say(String), Said, Back, /// written now, and what is begun: for a program that says where one writes in it
    Pen(String, String) }

/// The picture behind everything: each of ours is a pair, for the day and for
/// the night, and follows the look; one chosen by the person stays as it is.
/// The picture of this name, and whether it may be made softer (one of ours that is a file).
pub fn wall_get(n: &str, w: i32, h: i32, dark: bool) -> (Arc<Image>, bool) {
    let own = !n.starts_with('/'); if own { let p = gfx::assets::dir().join(n); if !p.exists() { if let Some(i) = gfx::art::load(&p, w.max(h * 16 / 10)) { return (i, false); } } }
    let i = gfx::assets::picture(n).map(|i| (i, own)); i.or_else(|| gfx::assets::picture(&wall_of("wallpaper", dark)).map(|i| (i, true))).unwrap_or_else(|| (Image::new(8, 8), false))
}
pub fn wall_of(name: &str, dark: bool) -> String { if name.starts_with('/') { name.into() } else { format!("wallpapers/{name}_{}.png", if dark { "dark" } else { "light" }) } }
impl Board {
    pub fn new(w: i32, h: i32, scale: f32, conf: Conf, demo: bool) -> Board {
        std::mem::forget(gfx::Letters::round(true)); lang::set(&conf.lang); conf.way(); let theme = theme_of(&conf, &lang::time()); gfx::letters_of(theme.letters); let host = Host::new(demo); let (lw, lh) = (w as f32 / scale, h as f32 / scale); let p = || Pane::new(theme);
        let mut b = Board { aside: Default::default(), w: lw, h: lh, scale, screen: Image::bare(w, h), sides: vec![], plugs: serde_json::Value::Null, plugs_new: false, tint_new: true, outer: false, rend: Renderer::fast(), theme, host, apps: Apps::default(), now: 0.0, time: lang::time(), wall: Image::new(1, 1), wall_old: None, wall_name: String::new(), wall_fine: None, veil: Anim::at(1.0).with(Spring::new(1.1, 1.0)), rest: crate::rest::Rest::new(), wins: vec![], ids: 0, mouse: [lw / 2.0, lh / 2.0], grab: Grab::None, super_down: None, mods: [false; 4], snap: None, snap_on: None, turns: 0, dict: crate::dictate::Dictate::new(), pen: Default::default(), ghost: Motion::new([0.0; 4]).with(Spring::new(0.34, 0.74)), ghost_a: Anim::at(0.0).with(Spring::SMOOTH), space: 0, spaces: 2, space_x: Anim::at(0.0).with(Spring::new(0.5, 0.9)), mission: Anim::at(0.0).with(Spring::new(0.46, 0.8)), mission_on: false, mission_app: None, swipe: None,
            wet: false, owed: false, missed: Region::default(), last: Default::default(), begun: false, hand: Default::default(), hdr: conf.hdr, lamp: None, eyes: crate::eyes::Eyes::new(), usage: crate::usage::Usage::load(), stays: crate::stay::Stays::load(), stands: vec![], foreign: false, bared: vec![], cornered: -1.0, dues: Default::default(), shutting: (0, -9.0), cast: Default::default(), shuts: vec![], pulled: None, chores: Default::default(), dock: crate::dock::Dock::new(theme), bar: crate::bar::Bar::new(theme), menu: crate::menu::Menus::default(), control: p().grow(0.86, 0.92, 0.0).spring(Spring::new(0.42, 0.68)), page: 0, ask_pass: None, join: Default::default(), notes: crate::notes::Notes::new(theme), spot: crate::spot::Spot::new(theme), pad: crate::pad::Pad::new(theme), lock: crate::lock::Lock::new(theme), setup: None, miria: crate::miria::Miria::new(theme), shot: crate::shot::Shot::new(theme), osd: crate::notes::Osd::new(), switcher: crate::pad::Switcher::default(), widgets: crate::widgets::Widgets::new(theme), about: p().grow(0.8, 0.5, 0.5).spring(Spring::BOUNCY), clients: crate::clients::Clients::default(), link: Default::default(), near: Default::default(), petal: crate::petal::Drops::new(theme), off: crate::off::Off::new(theme), finger: Default::default(), parts: Default::default(), stale: true, item: None, clip: String::new(), desk: crate::desk::Desk::new(theme), fold: crate::fold::Fold::new(theme), held: [0.0; 2], idle: 0.0, dozed: false, saver: crate::saver::Saver::new(), wall_lum: 0.0, quit: false, agenda: Default::default(), cursor: ui::Cursor::Arrow, power: None, night: Anim::at(conf.night as u8 as f32).with(Spring::new(1.2, 1.0)), dirty: true, drawn: 0, puts: vec![], sign_for: None, ways: vec![], said: vec![], wall_soft: Image::new(1, 1), wall_top: 0.0, dialog: None, modes: vec![], display: None, mode_try: 0.0, device: serde_json::Value::Null, clips: vec![], tip: None, carried: false, conf };
        b.conf.sort_boards(); b.pen_look(); b.dress(); b.eyes_look(); b.habits(); sysanim::set_reduce_motion(b.conf.calm); sysanim::set_speed(b.conf.speed.max(0.1)); sysanim::set_soft(b.conf.bubbles); b.wallpaper(); b.wall_old = None; b.apps.own = b.conf.app_icons.clone(); b.apps.refresh(b.conf.developer, &b.conf.lang); b.veil.set(0.0); b.live_icons(); if crate::rescue_here() { b.start_rescue(); } else if !b.conf.done { b.start_setup(); } else { if !demo { crate::clients::one_terminal(); } b.link.begin(b.host.tx.clone(), demo); b.device_ask("device"); } b
    }
    /// Another size of the screen, or of everything on it.
    pub fn resize(&mut self, w: i32, h: i32, scale: f32) {
        let old = (self.w, self.h); self.scale = scale; self.w = w as f32 / scale; self.h = h as f32 / scale; self.screen = Image::bare(w, h); self.rend = Renderer::fast(); self.wall_name.clear(); self.wallpaper(); self.wall_old = None; let a = self.work(); let mut ids = vec![];
        for x in &mut self.wins { let r = x.r; if r.cx() < 0.0 || r.cx() > old.0 || r.cy() < 0.0 || r.cy() > old.1 { continue; } let nw = r.w.min(a.w - 16.0); let nh = r.h.min(a.h - 16.0); let k = |p: f32, l: f32, o: f32, n: f32| (p / (o - l).max(1.0)).clamp(0.0, 1.0) * (n - l).max(0.0); x.put(rect(k(r.x, r.w, old.0, self.w).round(), (a.y + k(r.y - a.y, r.h, old.1 - a.y, self.h - a.y)).round(), nw, nh)); ids.push((x.id, x.fit)); }
        for (i, f) in ids { if f != Fit::Free { self.fit(i, f); } else { self.resized(i); } } self.mouse = [self.mouse[0] / old.0 * self.w, self.mouse[1] / old.1 * self.h]; self.space_x.snap(self.space as f32); self.close_panels(); self.stale = true; self.dirty = true;
    }
    /// Time in which nothing was drawn. It counts all the same: a message goes
    /// away, and the Lock Screen gets tired, while nobody moves.
    pub fn pass(&mut self, dt: f32) {
        self.now += dt as f64; self.idle += dt; ui::pass(dt); if dt <= 0.0 { return; }
        self.notes.pass(dt); self.osd.pass(dt); self.shot.pass(dt); self.lock.pass(dt); self.rest.pass(dt); self.saver.pass(dt); if self.cornered > 0.0 { self.cornered += dt; }
        if let Some(p) = &mut self.power { if p.1 <= 1.6 { p.1 = (p.1 + dt).min(1.6); } } if let Some(s) = &mut self.setup { s.pass(dt); }
    }
    /// The calendar shows today, the clock the time.
    pub fn live_icons(&mut self) {
        use gfx::{Align, Lay, Path, Style, Xf}; let t = self.time; let make = |f: &dyn Fn(&mut Rec)| { let o = Image::new(256, 256); let mut c = Rec::new(256, 256, 1.0); c.fill(rect(0.0, 0.0, 256.0, 256.0), 90.0, white(1.0)); f(&mut c); Renderer::default().draw(&c.list, &o, &[], true); Image::from(256, 256, o.px().to_vec()) }; let lay = Lay { width: 256.0, align: Align::Center, lines: 1 };
        gfx::assets::put("calendar", make(&|c| { let m = gfx::text(&lang::short(lang::month(t.mon)).to_uppercase(), &Style::new(46.0, 700), &lay); c.text(&m, 0.0, 28.0, hex(0xff2d2d)); let d = gfx::text(&t.day.to_string(), &Style::new(136.0, 500), &lay); c.text(&d, 0.0, 142.0 - d.h / 2.0 + 14.0, black(1.0)); }));
        gfx::assets::put("clock", make(&|c| { let h = |c: &mut Rec, a: f32, l: f32, b: f32, w: f32, k: Color| { let (s, q) = a.sin_cos(); let mut p = Path::new(); p.go(128.0 - s * b, 128.0 + q * b); p.line(128.0 + s * l, 128.0 - q * l); c.path(&p.stroke(w, 1.0), &Xf::ONE, k); }; let tau = std::f32::consts::TAU; for i in 0..12 { let (s, q) = (i as f32 / 12.0 * tau).sin_cos(); let mut p = Path::new(); let r = if i % 3 == 0 { 88.0 } else { 95.0 }; p.go(128.0 + s * r, 128.0 - q * r); p.line(128.0 + s * 104.0, 128.0 - q * 104.0); c.path(&p.stroke(if i % 3 == 0 { 6.0 } else { 4.0 }, 1.0), &Xf::ONE, if i % 3 == 0 { black(0.85) } else { black(0.35) }); } let m = t.m as f32 / 60.0; h(c, ((t.h % 12) as f32 + m) / 12.0 * tau, 54.0, 0.0, 12.0, black(1.0)); h(c, m * tau, 84.0, 0.0, 9.0, black(1.0)); h(c, 0.75 * tau, 92.0, 22.0, 4.5, hex(0xff2d2d)); c.fill(rect(119.0, 119.0, 18.0, 18.0), 9.0, black(1.0)); c.fill(rect(124.0, 124.0, 8.0, 8.0), 4.0, white(1.0)); }));
    }
    pub fn px(&self, v: f32) -> f32 { (v * self.scale).round() / self.scale }
    pub fn wallpaper(&mut self) {
        let n = wall_of(&self.conf.wallpaper, self.theme.dark); if n == self.wall_name && self.wall.w == self.screen.w && self.wall.h == self.screen.h { return; }
        // (at the start it is there at once; later it is made on a thread, and nothing waits for it)
        let (w, h, dark, first) = (self.screen.w, self.screen.h, self.theme.dark, self.wall_name.is_empty()); let (tx, rx) = std::sync::mpsc::channel(); let got = first.then(|| wall_get(&n, w, h, dark)); if let Some(g) = &got { self.wall_set(g.0.cover(w, h)); }
        self.wall_name = n.clone(); self.wall_fine = Some((rx, !first)); let _ = std::thread::Builder::new().name("ground".into()).spawn(move || { let (i, fine) = got.unwrap_or_else(|| wall_get(&n, w, h, dark)); if fine || !first { let _ = tx.send(if fine { i.ground(w, h) } else { i.cover(w, h) }); } gfx::assets::leave("wallpapers/"); });
    }
    fn wall_set(&mut self, new: Arc<Image>) {
        let old = std::mem::replace(&mut self.wall, new); let mut a = Anim::at(0.0).with(Spring::new(0.8, 1.0)); a.set(1.0); self.wall_old = Some((old, a)); self.wall_soft = soft(&self.wall); let w = &self.wall_soft; let n = (w.w * (w.h / 18).max(1)) as usize; let lum = |p: &[u32]| p.iter().map(|p| { let k = |s: u32| (p >> s & 255) as f32 / 255.0; 0.299 * k(16) + 0.587 * k(8) + 0.114 * k(0) }).sum::<f32>() / p.len().max(1) as f32; self.wall_top = lum(&w.px()[..n]); self.wall_lum = lum(w.px()); self.stale = true;
    }
    /// What the icons wear.
    pub fn dress(&mut self) -> bool { let [r, g, b, _] = self.theme.accent.0; let q = |v: f32| (v * 255.0).round() as u32; gfx::assets::wear(&self.conf.icons, q(r) << 16 | q(g) << 8 | q(b), !self.theme.dark) }
    pub fn retheme(&mut self) { let t = theme_of(&self.conf, &self.time); if t == self.theme { return; } self.theme = t; gfx::letters_of(t.letters); for p in [&mut self.control, &mut self.petal.pane, &mut self.about, &mut self.notes.pane, &mut self.spot.pane, &mut self.pad.pane, &mut self.lock.pane, &mut self.miria.pane, &mut self.shot.pane, &mut self.widgets.pane, &mut self.desk.pane, &mut self.fold.pane, &mut self.off.pane] { p.ui.retheme(t); } for n in &mut self.notes.toasts { n.pane.ui.retheme(t); } self.dress(); self.menu.retheme(t); if let Some(s) = &mut self.setup { s.pane.ui.retheme(t); } self.clients.look(&self.conf, t.dark); self.wallpaper(); self.stale = true; }
    /// A choice has been changed: make it so.
    pub fn apply(&mut self, k: &str) {
        if matches!(k, "cursor" | "cursor_color" | "accent") && crate::cursor::wear(&self.conf) { self.dirty = true; if cfg!(target_os = "linux") { std::thread::spawn(crate::cursor::share); } }
        match k { "app_icons" => { self.apps.own = self.conf.app_icons.clone(); self.apps.forget(); self.apps.refresh(self.conf.developer, &self.conf.lang); } "loud" => if self.host.sys.volume > self.conf.loudest() { self.host.volume(1.0); }, "keys" | "layouts" => { if k == "keys" && !self.conf.layouts.contains(&self.conf.keys) { let k = self.conf.keys.clone(); self.conf.layouts.push(k); } self.conf.sort_boards(); self.pen_look(); } "mode" => self.mode_back(), "screen_tint" => self.tint_new = true, "screens" | "screen_lay" | "screen_modes" => self.plugs_new = true, "screen_main" => { self.main_goes(); self.plugs_new = true; } "hdr" => { self.hdr = self.conf.hdr; self.mode_try = 0.0; } "desk_icons" | "desk_sort" | "desk_piles" | "desk_free" => self.desk_lay(), "swaps" | "dots" | "caps" => self.habits(), "quiet_plan" | "quiet_from" | "quiet_to" | "quiet_days" => self.quiet_look(true), "focus" => { self.conf.quiet_auto = false; self.conf.quiet_until = 0.0; } "zoom" | "filter" | "filter_how" | "sticky" => self.eyes_look(), "h24" | "region" => { self.conf.way(); self.clients.look(&self.conf, self.theme.dark); } "lang" => { lang::set(&self.conf.lang); self.apps.forget(); self.apps.refresh(self.conf.developer, &self.conf.lang); self.clients.look(&self.conf, self.theme.dark); } "wallpaper" => self.wallpaper(), "icons" => { if self.dress() { let t = self.theme; self.theme.solid = !t.solid; self.retheme(); } } "calm" => sysanim::set_reduce_motion(self.conf.calm), "speed" => sysanim::set_speed(self.conf.speed.max(0.1)), "bubbles" => sysanim::set_soft(self.conf.bubbles), "developer" => { self.apps.refresh(self.conf.developer, &self.conf.lang); } "night" | "night_warm" => self.night.set(if self.conf.night { 0.3 + self.conf.night_warm } else { 0.0 }), _ => {} }
        if matches!(k, "aside" | "dock_side" | "dock_hide" | "dock_smart" | "bar_hide") { let v: Vec<(u32, Fit)> = self.wins.iter().filter(|w| !matches!(w.fit, Fit::Free | Fit::Full)).map(|w| (w.id, w.fit)).collect(); for (id, f) in v { self.fit(id, f); } }
        self.retheme(); self.stale = true; self.dirty = true; self.conf.save();
    }

    // ---- windows
    /// What the dock leaves, without the side where the other apps wait.
    pub fn beside(&self, [l, r, d]: [f32; 3]) -> [f32; 3] { match (self.aside_on(), self.conf.dock_side == "left") { (false, _) => [l, r, d], (_, true) => [l, r + crate::aside::ROOM, d], _ => [l + crate::aside::ROOM, r, d] } }
    pub fn desk_gaps(&self) -> [f32; 3] { self.beside(self.dock.gaps(&self.conf)) }
    pub fn work(&self) -> Rect { let [l, r, d] = if self.conf.dock_hide || self.conf.dock_smart { [0.0; 3] } else { self.dock.gaps(&self.conf) }; let [l, r, d] = self.beside([l, r, d]); let t = if self.conf.bar_hide { 0.0 } else { crate::bar::H }; rect(l, t, self.w - l - r, self.h - t - d) }
    pub fn new_win(&mut self, owner: Owner, app: &str, spec: Spec) -> u32 {
        self.ids += 1; let a = self.work_in(if self.setup.is_some() { self.main_r() } else { self.head_at(self.mouse[0], self.mouse[1]) }); let (w, h) = (spec.w.max(120.0).min(a.w - 40.0), spec.h.max(80.0).min(a.h - 16.0)); let n = self.wins.iter().filter(|w| w.seen() && w.space == self.space).count() as f32;
        let (x, y) = (a.x + (a.w - w) / 2.0 + (n % 6.0) * 28.0 - 40.0 * (n > 0.0) as u8 as f32, a.y + (a.h - h) * 0.42 + (n % 6.0) * 24.0 - 30.0 * (n > 0.0) as u8 as f32);
        let r = rect(self.px(x.clamp(a.x + 8.0, (a.right() - w - 8.0).max(a.x + 8.0))), self.px(y.clamp(a.y + 6.0, (a.bottom() - h - 6.0).max(a.y + 6.0))), self.px(w), self.px(h)); let r = self.stay_of(app, &spec).map_or(r, |q| rect(self.px(q.x), self.px(q.y), self.px(q.w), self.px(q.h))); let stay = if spec.key.is_empty() { String::new() } else { format!("{app}/{}", spec.key) }; let mut w = Win::new(self.ids, owner, app, spec, r, self.theme); w.stay = stay; w.space = self.space; self.lay(w); self.stale = true; self.ids
    }
    pub fn win(&mut self, id: u32) -> Option<&mut Win> { self.wins.iter_mut().find(|w| w.id == id) }
    pub fn top(&self) -> Option<usize> { self.wins.iter().enumerate().filter(|(_, w)| w.seen() && w.space == self.space).max_by_key(|(_, w)| w.turn).map(|x| x.0) }
    /// On top of the others of its kind: those that stay above are always the last.
    fn lay(&mut self, mut w: Win) { self.desk_focus(false); self.turns += 1; w.turn = self.turns; let i = if w.above { self.wins.len() } else { self.wins.iter().position(|w| w.above).unwrap_or(self.wins.len()) }; self.wins.insert(i, w); }
    pub fn above(&mut self, id: u32, on: bool) { let Some(i) = self.wins.iter().position(|w| w.id == id) else { return }; let mut w = self.wins.remove(i); w.above = on; self.lay(w); self.refocus(); self.stale = true; }
    /// A little window in the corner, over everything (a film while one works), and back.
    pub fn little(&mut self, id: u32, w: f32, h: f32) {
        let (a, k) = (self.work(), self.scale); let p = |v: f32| (v * k).round() / k; if self.win(id).is_some_and(|w| w.fit != Fit::Free) { self.fit(id, Fit::Free); } let Some(q) = self.win(id) else { return };
        let (r, on) = if w > 0.0 { if q.little.is_none() { q.little = Some((q.r, (q.spec.min_w, q.spec.min_h), q.above)); } (q.spec.min_w, q.spec.min_h) = (200.0, 112.0); let (w, h) = (w.clamp(200.0, a.w * 0.6), h.clamp(112.0, a.h * 0.6)); (rect(a.right() - w - 18.0, a.bottom() - h - 18.0, w, h), true) } else { let Some((r, m, on)) = q.little.take() else { return }; (q.spec.min_w, q.spec.min_h) = m; (r, on) };
        q.go(rect(p(r.x), p(r.y), p(r.w), p(r.h))); self.above(id, on); self.resized(id);
    }
    /// The window in front, unless the keys are for the desktop itself.
    pub fn active(&self) -> Option<&Win> { if self.desk.on { return None; } self.top().map(|i| &self.wins[i]) }
    pub fn raise(&mut self, id: u32) {
        let Some(i) = self.wins.iter().position(|w| w.id == id) else { return }; let mut w = self.wins.remove(i); if w.min { w.min = false; w.down.set(0.0); }
        let s = w.space; self.lay(w); if s != self.space { self.go_space(s); } self.refocus();
    }
    pub fn refocus(&mut self) {
        let a = self.active().map(|w| w.id); let mut say = vec![]; let blocked = self.setup.is_some();
        for w in &mut self.wins { let on = Some(w.id) == a && !blocked; if w.ui.back == on { w.ui.back = !on; w.ui.dirty = true; } if (w.focus.goal() == 1.0) != on { w.focus.set(on as u8 as f32); match w.owner { Owner::Client(c, n) => say.push((c, ToApp::Active { win: n, on })), Owner::Way(n) => self.ways.push(WayOut::Active(n, on)), _ => {} } } }
        for (c, m) in say { self.clients.send(c, &m); } self.stale = true; self.dirty = true;
    }
    /// The program itself asks for it: one whose size is not for the person to change may well want the whole screen (games do).
    pub fn wants(&mut self, id: u32, f: Fit) { let was = self.win(id).map(|w| std::mem::take(&mut w.spec.fixed)); self.fit(id, f); if let (Some(x), Some(w)) = (was, self.win(id)) { w.spec.fixed = x; } }
    pub fn fit(&mut self, id: u32, f: Fit) {
        let old = self.wins.iter().find(|w| w.id == id).map_or(self.main_r(), |w| w.r); let head = match self.snap_on.take() { Some((x, y)) => self.head_at(x, y), None => self.head_of(old) }; let a = self.work_in(head); let g = 8.0; let (hw, hh) = ((a.w - 3.0 * g) / 2.0, (a.h - 3.0 * g) / 2.0); let p = |v: f32| (v * self.scale).round() / self.scale;
        let Some(w) = self.wins.iter_mut().find(|w| w.id == id) else { return }; if w.spec.fixed && f != Fit::Free { return; } if w.fit == Fit::Free && f != Fit::Free { w.old = Some(w.r); }
        let r = match f { Fit::Free => w.old.take().unwrap_or(w.r), Fit::Full => head, Fit::All => rect(a.x + g, a.y + g, a.w - 2.0 * g, a.h - 2.0 * g), Fit::Left => rect(a.x + g, a.y + g, hw, a.h - 2.0 * g), Fit::Right => rect(a.x + 2.0 * g + hw, a.y + g, hw, a.h - 2.0 * g), Fit::Top => rect(a.x + g, a.y + g, a.w - 2.0 * g, hh), Fit::Bottom => rect(a.x + g, a.y + 2.0 * g + hh, a.w - 2.0 * g, hh), Fit::TopLeft => rect(a.x + g, a.y + g, hw, hh), Fit::TopRight => rect(a.x + 2.0 * g + hw, a.y + g, hw, hh), Fit::BottomLeft => rect(a.x + g, a.y + 2.0 * g + hh, hw, hh), Fit::BottomRight => rect(a.x + 2.0 * g + hw, a.y + 2.0 * g + hh, hw, hh) };
        w.fit = f; w.go(rect(p(r.x), p(r.y), p(r.w), p(r.h))); self.resized(id); self.stale = true;
    }
    pub fn resized(&mut self, id: u32) { let s = self.scale; let Some(w) = self.wins.iter().find(|w| w.id == id) else { return }; match w.owner { Owner::Client(c, n) => { let m = ToApp::Size { win: n, w: w.r.w, h: w.r.h }; self.clients.send(c, &m); } Owner::Way(n) => { let t = w.top(); self.ways.push(WayOut::Size(n, w.r.w as i32, (w.r.h - t) as i32, w.fit)); let _ = s; } _ => {} } }
    pub fn close_win(&mut self, id: u32) {
        self.shutting = (id, self.now);
        let Some(w) = self.wins.iter_mut().find(|w| w.id == id) else { return };
        match w.owner { Owner::Client(c, n) => { self.clients.send(c, &ToApp::Closing { win: n }); } Owner::Way(n) => self.ways.push(WayOut::Close(n)), Owner::Own(_) => { w.close(); self.refocus(); } }
    }
    pub fn gone(&mut self, id: u32) { self.stay_look();
        // (many programs of others only hide when their last window is closed, and there they would stay without anybody seeing them)
        if self.conf.close_ends && self.shutting.0 == id && self.now - self.shutting.1 < 20.0 { if let Some(a) = self.wins.iter().find(|w| w.id == id && matches!(w.owner, Owner::Way(_))).map(|w| w.app.clone()) { self.shuts.push((a, self.now + 3.0)); } } if let Some(w) = self.win(id) { w.close(); } self.refocus(); }
    /// Programs whose last window was closed end, unless they play something or are open again.
    fn shuts_tick(&mut self) {
        if self.shuts.is_empty() { return; } let now = self.now; let due: Vec<String> = self.shuts.iter().filter(|s| s.1 <= now).map(|s| s.0.clone()).collect(); self.shuts.retain(|s| s.1 > now);
        for a in due { let game = a == "steam" && self.wins.iter().any(|w| !w.dying && matches!(w.owner, Owner::Way(_)) && w.app != a); let plays = self.clients.live().is_some_and(|n| n.live.on && self.apps.by_wm(&n.app) == a); if game || plays || self.wins.iter().any(|w| w.app == a && !w.dying) { continue; } self.clients.quit(&a); }
    }
    /// All windows out of the way; once more, and they are back.
    pub fn show_desk(&mut self) {
        let l: Vec<u32> = self.wins.iter().filter(|w| !w.min && !w.dying && w.space == self.space).map(|w| w.id).collect();
        if l.is_empty() { for id in std::mem::take(&mut self.bared) { if let Some(w) = self.win(id) { w.min = false; w.down.set(0.0); } } } else { for w in &mut self.wins { if l.contains(&w.id) { w.min = true; w.down.set(1.0); } } self.bared = l; }
        self.stale = true; self.refocus();
    }
    /// The pointer rests in a corner that has something to do.
    fn corner(&mut self, dt: f32) {
        let [x, y] = self.mouse; if !self.on_main(x, y) { self.cornered = 0.0; return; } let (e, f) = (x < 2.0, x > self.w - 3.0); let (u, d) = (y < 2.0, y > self.h - 3.0); let i = match (e, f, u, d) { (true, _, true, _) => 0, (_, true, true, _) => 1, (true, _, _, true) => 2, (_, true, _, true) => 3, _ => { self.cornered = 0.0; return; } };
        if self.cornered < 0.0 || !matches!(self.grab, Grab::None) || !self.free() { return; } self.cornered += dt; if self.cornered < 0.12 { ui::later(0.12 - self.cornered); return; } self.cornered = -1.0;
        match self.conf.corners[i].as_str() { "mission" => self.toggle(P::Mission), "pad" => self.toggle(P::Pad), "notes" => self.toggle(P::Notes), "control" => self.toggle(P::Control), "desktop" => self.show_desk(), "lock" => self.lock_now(), "sleep" => self.set_power("sleep"), "screen" => self.rest_now(), "sticky" => self.start_with("stickies", "new"), _ => {} }
    }
    pub fn minimize(&mut self, id: u32) { if let Some(w) = self.win(id) { w.min = true; w.down.set_with(1.0, Spring::new(0.78, 1.0)); } self.stale = true; self.refocus(); }
    /// One desktop less: its windows go to the one beside it.
    pub fn drop_space(&mut self, s: i32) {
        if self.spaces < 2 || s < 0 || s >= self.spaces { return; } let less = |x: i32| if x >= s { (x - 1).max(0) } else { x }; for w in &mut self.wins { w.space = less(w.space); } let to = less(self.space); self.spaces -= 1; self.space = to; self.space_x.snap(to as f32); self.stale = true; self.dirty = true; self.refocus();
    }
    pub fn go_space(&mut self, s: i32) { let s = s.clamp(0, self.spaces - 1); if s != self.space { self.desk_focus(false); self.space = s; for w in self.wins.iter_mut().filter(|w| w.above) { w.space = s; } } self.space_x.set(s as f32); self.refocus(); }

    /// Start a program, or bring it to the front.
    /// The windows of an app come forward, if it has any.
    fn to_front(&mut self, id: &str) -> bool {
        let mine: Vec<u32> = self.wins.iter().filter(|w| w.app == id && !w.dying).map(|w| w.id).collect(); let Some(l) = mine.last() else { return false }; for i in &mine { if let Some(w) = self.win(*i) { if w.min { w.min = false; w.down.set_with(0.0, Spring::new(0.66, 1.0)); } } } self.raise(*l); true
    }
    /// Who opens an app sees the screen. That counts like a password that was typed (astrad/src/card.rs): with an account
    /// that is opened by itself nobody types one.
    fn somebody(&mut self) { if self.idle < 3.0 && !self.host.demo && self.setup.is_none() { static ONCE: std::sync::Once = std::sync::Once::new(); ONCE.call_once(|| { std::thread::spawn(|| { let _ = crate::host::root("screen", "seen".into()); }); }); } }
    pub fn open_app(&mut self, id: &str) { self.somebody();
        if id == "petal" { return self.petal_open(vec![]); } self.close_panels(); if self.to_front(id) { return; }
        if let Some(c) = self.clients.by_app(id) { self.clients.send(c, &ToApp::Reopen); return; }
        let Some(a) = self.apps.get(id).cloned() else { self.said.push(format!("open {id}")); self.dock.bounce(id); return }; self.dock.bounce(id); self.conf.launched.retain(|x| x != id); self.conf.launched.insert(0, id.into()); self.conf.launched.truncate(24); self.clients.launch(&a, &[], &self.conf); self.stale = true;
    }
    pub fn start_with(&mut self, id: &str, what: &str) { self.somebody(); if id == "petal" { return self.petal_open(vec![what.into()]); } self.close_panels(); if let Some(c) = self.clients.by_app(id) { self.clients.send(c, &ToApp::Files(vec![what.into()])); if let Some(w) = self.wins.iter().rev().find(|w| w.app == id && !w.dying).map(|w| w.id) { self.raise(w); } } else if let Some(a) = self.apps.get(id).cloned() { self.dock.bounce(id); self.clients.launch(&a, &[what.into()], &self.conf); } }
    pub fn open_file(&mut self, f: &str) { self.open_from("", f) }
    /// `from`: the app that asks for it.
    pub fn open_from(&mut self, from: &str, f: &str) {
        // (a link to the site of an app that is here opens in it, at the right place; its own links to that site are meant for the browser)
        if let Some(id) = self.apps.leads(f).filter(|x| *x != from).map(String::from) { self.start_with(&id, f); return; }
        if f.starts_with("http:") || f.starts_with("https:") { let a = self.apps.opens("http", self.conf.openers.get("http").map(|s| s.as_str())).and_then(|a| self.apps.get(a)).cloned(); if let Some(a) = a { self.to_front(&a.id); self.dock.bounce(&a.id); self.clients.launch(&a, &[f.into()], &self.conf); } return; }
        // (a page of our Market on the web; it may only show, not install)
        if let Some(x) = f.strip_prefix("astra-market:") { if x.starts_with("app:") || x.starts_with("linux:") { self.start_with("market", x); } return; }
        if f.starts_with("tel:") { self.start_with("calls", f); return; } if f.starts_with("mailto:") { let a = self.apps.opens("mailto", Some(self.conf.openers.get("mailto").map_or("mail", |s| s))).unwrap_or("mail").to_string(); self.start_with(&a, f); return; }
        // (an app that has its place already is started; one from elsewhere is shown to the person first)
        if f.ends_with(".apkg") || f.ends_with(".desktop") { if let Some(id) = self.app_behind(f).map(|a| a.id.clone()) { self.open_app(&id); return; } }
        // (the Trash and Downloads are places that are always there, even before anything was put into them)
        let p = std::path::Path::new(f); if !p.exists() && (p == crate::host::bin() || f == self.downloads()) { let _ = std::fs::create_dir_all(p); }
        let ext = f.rsplit('.').next().unwrap_or("").to_lowercase(); let id = if p.is_dir() { Some("files".to_string()) } else { self.apps.opens(&ext, self.conf.openers.get(&ext).map(|s| s.as_str())).map(Into::into) };
        match id { Some(id) => { if let Some(c) = self.clients.by_app(&id) { self.clients.send(c, &ToApp::Files(vec![f.into()])); if let Some(w) = self.wins.iter().rev().find(|w| w.app == id).map(|w| w.id) { self.raise(w); } } else if let Some(a) = self.apps.get(&id).cloned() { self.dock.bounce(&id); self.clients.launch(&a, &[f.into()], &self.conf); } } None => self.notify_own("question.fill", &t("No app opens this file"), f.rsplit('/').next().unwrap_or(f)) }
    }
    fn mod_bits(&self) -> u8 { let m = self.mods; (m[0] || m[2]) as u8 | (m[3] as u8) << 1 | (m[1] as u8) << 2 }
    pub fn notify_own(&mut self, sym: &str, a: &str, b: &str) { let n = wire::Note { title: a.into(), text: b.into(), symbol: sym.into(), ..Default::default() }; self.add_note(None, "astra", n); }
    pub fn close_panels(&mut self) { self.control.show(false); self.petal.pane.show(false); self.fold.pane.show(false); self.notes.pane.show(false); self.spot.hide(); self.pad.pane.show(false); self.menu.close(); self.set_mission(false); self.bar.open = None; self.no(); self.stale = true; }
    /// Before a sign of the bar opens its window: what another one had opened goes away.
    pub fn alone(&mut self) { self.close_panels(); if self.miria.pane.shown { self.miria_open(false); } }
    /// A question that was not answered counts as no.
    pub fn no(&mut self) { if self.about.shown { if let Some(Msg::Yes(c, id)) = self.dialog.as_ref().and_then(|d| d.go.as_deref()) { self.clients.send(*c, &ToApp::Answer { id: *id, ok: true, with: false.into() }); } if let Some(Msg::Bus(i, _)) = self.dialog.as_ref().and_then(|d| d.go.as_deref()) { crate::portal::done(*i, 1, vec![]); } if let Some(Msg::Rights(_)) = self.dialog.as_ref().and_then(|d| d.go.as_deref()) { crate::rights::no(); } if let Some(Msg::Cast(_)) = self.dialog.as_ref().and_then(|d| d.go.as_deref()) { self.cast_no(); } if let Some(Msg::BtSaid(_)) = self.dialog.as_ref().and_then(|d| d.go.as_deref()) { crate::bt::said(false); } self.dialog = None; } self.about.show(false); }
    pub fn panel(&self, p: P) -> bool { match p { P::Control => self.control.shown, P::Notes => self.notes.pane.shown, P::Spot => self.spot.pane.shown, P::Pad => self.pad.pane.shown, P::Mission => self.mission_on, P::Miria => self.miria.pane.shown, P::Petal => self.petal.pane.shown } }
    fn over_petal(&self, x: f32, y: f32) -> bool { self.bar.items.iter().any(|(k, r)| matches!(k, crate::bar::B::Petal(..)) && y < crate::bar::H && x >= r.x && x < r.right()) }
    pub fn set_mission(&mut self, on: bool) { if on != self.mission_on { self.mission_on = on; self.mission.set(on as u8 as f32); self.stale = true; } }
    /// All windows of one app beside each other.
    pub fn show_app(&mut self, id: &str) { let on = !(self.mission_on && self.mission_app.as_deref() == Some(id)); self.close_panels(); if on && self.wins.iter().any(|w| w.app == id && w.seen() && w.space == self.space) { self.mission_app = Some(id.into()); self.set_mission(true); } }
    pub fn toggle(&mut self, p: P) { let on = !self.panel(p); if on && matches!(p, P::Control | P::Notes | P::Spot) { self.alone(); } else if p != P::Miria { self.close_panels(); } match p { P::Control => { self.page = 0; self.bar.net = false; self.notes.hush(); self.control.show(on) } P::Notes => { self.notes.seen(); self.notes.pane.show(on) } P::Spot => if on { self.spot.start(); }, P::Pad => { self.pad.find.clear(); self.pad.pane.show(on) } P::Mission => { if on { self.mission_app = None; } self.set_mission(on) } P::Miria => { self.notes.hush(); self.miria_open(on) } P::Petal => if on { self.petal_open(vec![]); } } self.stale = true; }

    pub fn handle(&mut self, m: Msg) {
        self.stale = true; self.dirty = true;
        match m {
            Msg::None => {} Msg::Open(a) => self.open_app(&a), Msg::Start(a, w) => self.start_with(&a, &w), Msg::OpenFile(f) => { self.close_panels(); self.open_file(&f) } Msg::Url(u) => { self.close_panels(); self.open_file(&u) } Msg::Panel(p) => self.toggle(p), Msg::CloseAll => self.close_panels(),
            Msg::Wifi(on) => self.host.wifi(on), Msg::Bt(on) => self.host.bluetooth(on), Msg::Vol(v) => { let m = self.conf.loudest(); self.host.volume(v as f32 * m); }, Msg::Bright(v) => self.host.light((v as f32).max(0.02)), Msg::Mute => self.host.mute(), Msg::Dark(on) => { self.conf.shade = if on { Shade::Dark } else { Shade::Light }; self.apply("shade") } Msg::Focus(on) => { self.conf.focus = on; self.apply("focus") } Msg::Night(on) => { self.conf.night = on; self.apply("night") } Msg::Saver(on) => self.host.saver(on), Msg::Awake(on) => { self.host.sys.awake = on; }
            Msg::BtSaid(y) => crate::bt::said(y), Msg::Page(p) => { self.page = p; if p != 1 { self.ask_pass = None; } } Msg::Join(n) => { let k = self.host.sys.nets.iter().find(|x| x.name == n).cloned(); if let Some(k) = k { if k.on { return; } if k.locked && !k.saved { self.ask_pass = Some((n, String::new(), false)); } else { self.join = (n.clone(), String::new()); self.host.join(n, None, (0, 1)); } } } Msg::JoinText(s) => if let Some(a) = &mut self.ask_pass { a.1 = s; a.2 = false; }, Msg::JoinGo => if let Some((n, p, _)) = self.ask_pass.clone() { self.join = (n.clone(), String::new()); self.host.join(n, Some(p), (0, 1)); },
            Msg::BtDev(mac) => { let on = self.host.sys.devs.iter().find(|d| d.mac == mac).is_some_and(|d| d.on); let m = mac.clone(); self.host.change(move |s| for d in &mut s.devs { if d.mac == mac { d.on = !on; } }, move || { if let Err(e) = crate::bt::join(&m, !on) { crate::log(&format!("bluetooth: {e}")); } }); }
            Msg::Out(id) => { let i = id.clone(); self.host.change(move |s| { let l = if s.ins.iter().any(|o| o.0 == id) { &mut s.ins } else { &mut s.outs }; for o in l { o.2 = o.0 == id; } }, move || crate::speak::take(&i)); }
            Msg::Power(p) => self.set_power(p), Msg::Off(o) => self.off_do(o), Msg::Lock => { self.close_panels(); self.lock_now() } Msg::About => { self.close_panels(); self.dialog = None; self.about.show(true) }
            Msg::Win(id, w) => match w { W::Close => self.close_win(id), W::Min => self.minimize(id), W::Zoom => { let f = self.win(id).map_or(Fit::Free, |w| w.fit); self.fit(id, if f == Fit::Free { Fit::All } else { Fit::Free }) } W::Full => { let f = self.win(id).map_or(Fit::Free, |w| w.fit); self.fit(id, if f == Fit::Full { Fit::Free } else { Fit::Full }) } W::Left => self.fit(id, Fit::Left), W::Right => self.fit(id, Fit::Right), W::Front => { self.set_mission(false); self.raise(id) } W::Above => { let on = self.win(id).is_some_and(|w| w.above); self.above(id, !on); } }, Msg::Fit(id, f) => self.fit(id, f),
            Msg::NoteTap(n) => self.note_tap(n, 0), Msg::NoteDo(n, a) => self.note_tap(n, a), Msg::NoteClose(n) => { self.near_closed(n); self.notes_told(|e| e.id == n); self.notes.close(n) } Msg::NoteClear => { self.notes_told(|_| true); let l: Vec<u64> = self.notes.list.iter().map(|e| e.id).collect(); for i in l { self.near_closed(i); } self.notes.clear() } Msg::Near(n) => self.near_do(n), Msg::Drop(d) => self.petal_do(d), Msg::Desk(d) => self.desk_do(d), Msg::NoteGroup(a) => self.notes.group(&a),
            Msg::Kill(a) => self.kill(&a), Msg::Hide(a) => { let v: Vec<u32> = self.wins.iter().filter(|w| w.app == a && w.seen()).map(|w| w.id).collect(); for i in v { self.minimize(i); } } Msg::Again(a, n) => if let Some(mut x) = self.apps.get(&a).cloned() { if let Some(e) = n.and_then(|n| x.acts.get(n)) { x.exec = e.1.clone(); } self.clients.launch(&x, &[], &self.conf); }, Msg::Command(c, a) => self.clients.send(c, &ToApp::Command { act: a }), Msg::Pin(a, on) => { self.conf.dock.retain(|x| *x != a); if on { self.conf.dock.push(a); } self.apply("dock") } Msg::Quit(a) => { if let Some(c) = self.clients.by_app(&a) { self.clients.send(c, &ToApp::Quit); } let v: Vec<u32> = self.wins.iter().filter(|w| w.app == a).map(|w| w.id).collect(); for i in v { if matches!(self.win(i).map(|w| w.owner), Some(Owner::Way(_) | Owner::Own(_))) { self.close_win(i); } } self.clients.quit(&a); }
            Msg::Keys(k) => match k.as_str() { "next" => self.pen_next(), "plain" => self.pen_plain(), _ => self.pen_take(k) }, Msg::Tray(_) => {} Msg::StandOff(x) => { let w = self.stands.iter().find(|s| s.x == x).map(|s| s.win); if let Some(w) = w { self.close_win(w); } } Msg::Spot(s) => self.spot_do(s), Msg::Pad(a) => self.pad_do(a), Msg::Lok(l) => self.lock_do(l), Msg::Set(s) => self.setup_do(s), Msg::Miria(m) => self.miria_do(m), Msg::Shot(c) => self.shot_do(c), Msg::Media(k) => self.media(k), Msg::Ask(q) => { self.close_panels(); self.miria_open(true); self.miria_do(crate::miria::M::Say(q)) } Msg::Cal(n) => self.notes.month += n, Msg::Space(n) => self.go_space(n), Msg::Settings(p) => { self.close_panels(); let a = "settings"; if let Some(c) = self.clients.by_app(a) { self.clients.send(c, &ToApp::Files(vec![format!("page:{p}")])); self.open_app(a); } else if let Some(x) = self.apps.get(a).cloned() { self.dock.bounce(a); self.clients.launch(&x, &[format!("page:{p}")], &self.conf); } } Msg::Conf(k, v) => if !self.special(&k, &v) && self.conf.set(&k, v) { self.apply(&k); if let Some(c) = self.clients.by_app("settings") { self.clients.send(c, &ToApp::News("conf".into())); } }, Msg::Bus(id, yes) => self.portal_said(id, yes), Msg::Rights(r) => self.rights_do(r), Msg::Cast(c) => self.cast_do(c), Msg::Or(c, id) => { self.dialog = None; self.about.show(false); self.clients.send(c, &ToApp::Answer { id, ok: true, with: "no".into() }); } Msg::Yes(c, id) => { self.dialog = None; self.about.show(false); self.clients.send(c, &ToApp::Answer { id, ok: true, with: true.into() }); }
        }
    }
    /// The resolution that the settings say.
    pub fn mode_back(&mut self) { self.mode_try = 0.0; self.hdr = self.conf.hdr; self.display = Some(serde_json::json!({ "mode": self.conf.mode })); }
    pub fn set_power(&mut self, p: &'static str) {
        self.close_panels(); if p == "sleep" { if self.conf.lock_wait >= 0 { self.lock_now(); } if !self.host.demo { if let Some(f) = crate::host::to_sleep() { self.host.job(f); } } return; }
        // all windows go, the light goes, then the computer
        self.clients.quit_all(); for w in &mut self.wins { w.close(); } self.power = Some((p, 0.0)); self.veil.set_with(1.0, Spring::new(0.9, 1.0));
    }
    pub fn media(&mut self, k: &'static str) { let Some(n) = self.clients.live() else { return }; if k == "open" { let id = self.apps.by_wm(&n.app); if self.wins.iter().any(|w| w.app == id && !w.dying) || matches!(n.who, crate::clients::Who::App(_)) { self.open_app(&id); return; } } match n.who { crate::clients::Who::App(c) => { let a = n.live.act + match k { "next" => 1, "prev" => 2, _ => 0 }; self.clients.send(c, &ToApp::Command { act: a }); } crate::clients::Who::Bus(b) => crate::music::tell(&b, k) } }

    // ---- time
    /// true: something is to be drawn
    pub fn tick(&mut self, dt: f32) -> bool {
        let sec = self.now as u64; self.now += dt as f64; crate::host::SEEK.store(if self.setup_nets() { 2 } else if self.control.shown && self.page == 1 || crate::host::looked() { 1 } else { 0 }, std::sync::atomic::Ordering::Relaxed); if self.control.shown && self.page == 2 { crate::bt::watch(); } self.idle += dt; if sec / 2 != self.now as u64 / 2 { if self.agenda.look() { self.stale = true; } if self.apps.refresh(self.conf.developer, &self.conf.lang) { self.stale = true; } self.chores(); self.rescue_watch(); } self.desk_look(); if sec != self.now as u64 && self.setup_nets() { self.stale = true; } if sec != self.now as u64 { self.usage_tick(); self.chat_here(); if matches!(self.grab, Grab::None) { self.stay_look(); } } if sec != self.now as u64 && self.setup.is_none() && self.now < 60.0 && self.now as u64 % 10 == 1 && !crate::sky::now().known { self.sky_get(); } if sec != self.now as u64 && self.setup.is_none() { self.near_tick(); } if sec != self.now as u64 && self.now as u64 % 240 == 17 && self.conf.miria && !self.host.demo { crate::models::again(); } if sec != self.now as u64 && self.setup.is_none() { for (app, o) in self.dues.look() { self.wake_up(); if o.ring { self.start_with(&app, &format!("ring:{}", o.id)); } else { let n = wire::Note { title: o.title, text: o.text, symbol: o.symbol, ..Default::default() }; self.add_note(None, &app, n); crate::sound::play("note"); } } } let tm = lang::time(); if (tm.h, tm.m) != (self.time.h, self.time.m) { self.time = tm; self.quiet_look(false); self.stale = true; if self.setup.is_none() && (!crate::sky::now().known || tm.m % 20 == 0) { self.sky_get(); } self.live_icons(); if self.conf.shade == Shade::Auto { self.retheme(); } self.apps.refresh(self.conf.developer, &self.conf.lang); }
        let was = (self.host.sys.net.clone(), self.host.sys.cable); let (ch, back) = self.host.poll(); if ch { self.stale = true; let n = &self.host.sys; if (n.cable || !n.net.is_empty()) && (n.net != was.0 || n.cable != was.1) && self.now > 5.0 { self.link_wake(); } } for (c, id, r) in back { self.answer(c, id, r); }
        if let Some((rx, other)) = &self.wall_fine { match rx.try_recv() { Ok(i) => { let other = *other; self.wall_fine = None; if (i.w, i.h) == (self.screen.w, self.screen.h) { if other { self.wall_set(i); } else { self.wall = i; self.stale = true; } } } Err(std::sync::mpsc::TryRecvError::Disconnected) => self.wall_fine = None, _ => {} } }
        self.sides_tick(); self.portal_tick(); self.rights_tick(); self.cast_tick(); self.hand_tick(); self.drain(); /* (what was done belongs to the window as it was then) */ for (c, m) in self.clients.poll() { self.client(c, m); } if crate::music::news() || sec != self.now as u64 && (self.control.shown || self.notes.pane.shown || self.lock.on) && self.clients.live().is_some_and(|n| n.live.on && matches!(n.who, crate::clients::Who::Bus(_))) { self.stale = true; }
        for (id, bad) in self.clients.ended() { self.stale = true; self.dock.landed(&id); if bad { let n = self.apps.name(&id); self.notify_own("warning-circle.fill", &t("The app could not be opened"), &n); } } if sec != self.now as u64 { self.shuts_tick(); for a in self.clients.quits() { if !self.wins.iter().any(|w| w.app == a && !w.dying) { self.clients.end(&a); } } } if sec / 3 != self.now as u64 / 3 { for id in self.clients.coming() { self.dock.nudge(&id); } } self.miria_tick(dt); self.spot_tick(); self.corner(dt);
        if self.mode_try > 0.0 && self.now > self.mode_try { self.mode_back(); self.no(); }
        if self.power.is_some() { if let Some(p) = &mut self.power { p.1 += dt; if p.1 > 1.6 && p.1 - dt <= 1.6 { let k = p.0; self.said.push(format!("power {k}")); if !self.host.demo { self.host.job(move || { let _ = crate::host::root("power", k.into()); }); } } } }
        if !self.begun && self.now > 2.5 && self.free() { self.begun = true; if cfg!(target_os = "linux") { self.at_login(); } }
        self.finger_tick(); let mut go = self.parts_tick(dt) | self.rest_tick(dt) | self.puts_tick() | self.dict_tick(dt) | self.pen_tick(dt) | self.veil.tick(dt) | self.ghost.tick(dt) | self.ghost_a.tick(dt) | self.space_x.tick(dt) | self.mission.tick(dt) | self.night.tick(dt) | self.lock.tick(dt) | self.osd.tick(dt) | self.shot.tick(dt) | self.reel_tick() | self.switcher.tick(dt) | self.menu.tick(dt) | self.widgets.pane.tick(dt) | self.desk.tick(dt) | self.fold.pane.tick(dt) | self.about.tick(dt) | self.off.pane.tick(dt) | self.control.tick(dt) | self.petal.pane.tick(dt) | self.saver_tick(dt) | self.spot.tick(dt) | self.pad.tick(dt) | self.miria.tick(dt, self.now);
        go |= self.notes.tick(dt) | self.eyes.tick(dt, self.now); if let Some(o) = &mut self.wall_old { go = true; if !o.1.tick(dt) { self.wall_old = None; } } if let Some(i) = &mut self.item { go |= i.1.tick(dt); } if let Some(t) = &mut self.tip { go |= t.2.tick(dt); if !t.2.moving && t.2.val() == 0.0 { self.tip = None; } } if let Some(s) = &mut self.setup { go |= s.tick(dt); }
        self.aside_look(); go |= self.aside.tuck.tick(dt); for w in &mut self.wins { let was = w.down.val(); go |= w.tick(dt); if w.min && was < 0.86 && w.down.val() >= 0.86 { self.dock.gulp(&w.app); } if w.dying && w.age > 1e9 { w.age = 0.0; } }
        if self.setup.as_ref().is_some_and(|s| s.rescue.as_ref().is_some_and(|r| r.moves())) { self.stale = true; } let n = self.wins.len(); self.wins.retain(|w| !(w.dying && !w.open.moving)); if n != self.wins.len() { self.stale = true; go = true; } self.drain(); if self.setup.as_ref().is_some_and(|s| s.gone()) { self.setup = None; if std::env::var_os("ASTRA_SETUP").is_some() { self.host.job(|| { let _ = crate::host::root("user.done", serde_json::Value::Null); }); } self.refocus(); }
        go |= self.dock_tick(dt) | self.bar_tick(dt); if self.stale { self.stale = false; self.views(); go = true; } self.tips(); self.dirty |= go; self.dirty
    }
    /// Say again what the visible parts show.
    fn views(&mut self) { if self.off.pane.there() { self.off_view(); } if self.setup.is_some() { self.setup_view(); return; } self.dock_sync(); self.widgets_view(); if self.desk.writes() { self.desk_view(); } if self.fold.pane.there() { self.fold_view(); } if self.lock.there() { self.lock_view(); } if self.control.there() { self.control_view(); } if self.petal.pane.there() { self.petal_view(); } if self.notes.pane.there() { self.notes_view(); } self.toast_views(); if self.spot.pane.there() { self.spot_view(); } if self.pad.pane.there() { self.pad_view(); } if self.miria.pane.there() { self.miria_view(); } if self.about.there() { self.about_view(); } if self.shot.pane.there() { self.shot_view(); } }
    fn tips(&mut self) { let mut now: Option<(String, Rect)> = None; if self.grab == Grab::None && !self.menu.any() { if let Some(i) = self.under(self.mouse[0], self.mouse[1]) { let w = &self.wins[i]; now = w.ui.tip().map(|(s, r)| (s, r.shift(w.r.x, w.r.y))); } for p in [&self.control, &self.petal.pane, &self.notes.pane, &self.miria.pane] { if p.shown { if let Some((s, r)) = p.ui.tip() { now = Some((s, r.shift(p.r.x, p.r.y))); } } } }
        match (&mut self.tip, now) { (Some(t), Some(n)) if t.0 == n.0 => t.2.set(1.0), (_, Some(n)) => { let mut a = Anim::at(0.0).with(Spring::QUICK); a.set(1.0); self.tip = Some((n.0, n.1, a)); } (Some(t), None) => t.2.set(0.0), _ => {} } }

    /// What was done in windows and panels.
    fn drain(&mut self) {
        let mut say: Vec<(u32, ToApp)> = vec![]; let mut msgs = vec![]; let mut menus: Vec<(Vec<Item>, Rect, bool, MenuFor)> = vec![]; let mut outs: Vec<(u32, Out)> = vec![];
        let mods = self.mod_bits(); for w in &mut self.wins { for o in std::mem::take(&mut w.ui.out) { match (o, w.owner) { (Out::Event(e), Owner::Client(c, n)) => say.push((c, ToApp::Event { win: n, ev: e, gen: w.gen, mods })), (Out::Event(e), Owner::Own(_)) => msgs.extend(w.acts.msg(e.act, e.val)), (Out::Menu(i, r, at), _) => menus.push((i, r.shift(w.r.x, w.r.y), at, MenuFor::Win(w.id, w.gen))), (o, _) => outs.push((w.id, o)) } } }
        let mut ps: Vec<&mut Pane> = vec![&mut self.off.pane, &mut self.control, &mut self.petal.pane, &mut self.notes.pane, &mut self.spot.pane, &mut self.pad.pane, &mut self.lock.pane, &mut self.miria.pane, &mut self.shot.pane, &mut self.widgets.pane, &mut self.desk.pane, &mut self.fold.pane, &mut self.about]; if let Some(s) = &mut self.setup { ps.push(&mut s.pane); } for n in &mut self.notes.toasts { ps.push(&mut n.pane); }
        let mut aloud = None; let mut copies = vec![]; let mut pasted = false; let mut taken = None; for p in ps { let (m, o) = p.take(); msgs.extend(m); for x in o { match x { Out::Copy(s) => copies.push(s), Out::Paste => { let c = words(&self.clip); p.ui.paste(&c); pasted = true; } Out::Menu(i, r, at) => { let r = r.shift(p.r.x, p.r.y); let mut a = Acts::default(); if !i.iter().any(|i| ui::is_text(i.act)) { std::mem::swap(&mut a, &mut p.acts); } self.menu.acts = a; menus.push((i, r, at, MenuFor::Shell)); } Out::Drag(d, r) => taken = Some((d, r.shift(p.r.x, p.r.y))), Out::Say(s) => aloud = Some(s), _ => {} } } } if let Some((d, r)) = taken { self.fold.pane.show(false); self.carry(d, r); } if pasted { self.dirty = true; } for s in copies { self.copy(s); }
        for (c, m) in say { self.clients.send(c, &m); }
        for (id, o) in outs { match o { Out::Copy(s) => self.copy(s), Out::Paste => { let c = words(&self.clip); if let Some(w) = self.win(id) { w.ui.paste(&c); } } Out::Drag(d, r) => { let Some(w) = self.win(id) else { continue }; let r = r.shift(w.r.x, w.r.y); self.carry(d, r); } Out::Say(s) => aloud = Some(s), _ => {} } } if let Some(s) = aloud { self.read_out(&s); }
        for (mut i, r, at, f) in menus { for i in &mut i { if ui::is_text(i.act) { i.title = t(&i.title); } } let r = if at { rect(self.mouse[0], self.mouse[1], 0.0, 0.0) } else { r }; let th = self.theme; let o = self.head_of(rect(r.x, r.y, r.w.max(1.0), r.h.max(1.0))); self.menu.open(i, r, at, f, th, o); } for m in msgs { self.handle(m); }
        for (act, f, v) in std::mem::take(&mut self.menu.done) { self.menu_do(act, f, v); }
    }
    pub fn menu_do(&mut self, act: u32, f: MenuFor, _v: Val) { if ui::is_text(act) { self.text_do(act, f); } else { match f { MenuFor::Shell => { if let Some(m) = self.menu.acts.msg(act, Val::None) { self.handle(m); } } MenuFor::Win(id, gen) => if let Some(Owner::Client(c, n)) = self.win(id).map(|w| w.owner) { self.clients.send(c, &ToApp::Event { win: n, ev: ui::Event { act, val: Val::None }, gen, mods: 0 }); }, MenuFor::App(c) => self.clients.send(c, &ToApp::Command { act }) } } self.menu.close(); self.bar.open = None; self.stale = true; }
    /// Cut, copy and the like: in the field for which the menu was opened.
    fn text_do(&mut self, act: u32, f: MenuFor) {
        if let MenuFor::Win(id, _) = f { if let Some(w) = self.win(id) { w.ui.text_do(act); } return; } let mut ps: Vec<&mut Pane> = vec![&mut self.control, &mut self.petal.pane, &mut self.notes.pane, &mut self.spot.pane, &mut self.pad.pane, &mut self.lock.pane, &mut self.miria.pane, &mut self.desk.pane, &mut self.fold.pane, &mut self.about]; if let Some(s) = &mut self.setup { ps.push(&mut s.pane); } for n in &mut self.notes.toasts { ps.push(&mut n.pane); }
        for p in ps { if p.ui.menued { p.ui.menued = false; p.ui.text_do(act); } }
    }
    /// These files are in the hand now; they were there.
    /// Something that was dragged is let go here.
    /// (What comes from the program of somebody else is copied, not moved: it may still need it. So is what ctrl is held for.)
    pub fn let_go(&mut self, x: f32, y: f32, what: &str) { let mut took = false; let u = if self.over_petal(x, y) || self.petal.pane.has(x, y) { let r = self.petal.pane.r; took = true; if !self.petal.pane.shown || !self.petal.pane.ui.drop_at(x - r.x, y - r.y, what) { self.petal_open(what.lines().map(Into::into).collect()); } self.petal.pane.ui.leave(); None } else { self.under(x, y) }; if let Some(u) = u { let w = &mut self.wins[u]; let (a, c) = (x - w.r.x, y - w.r.y); let l; let what = if w.app == "files" && (self.foreign || self.mods[0]) { l = format!("copy:\n{what}"); &l } else { what }; took = w.ui.drop_at(a, c, what); w.ui.leave(); } if !took { took = self.dock_drop(x, y, what); } if !took && u.is_none() && y > crate::bar::H && !self.dock_under(x, y) && !self.mission_on { self.desk_drop(x, y, what); } }
    pub fn carry(&mut self, what: String, r: Rect) { let mut m = Motion::new(r.arr()).with(Spring::new(0.3, 0.7)).eps(0.05); m.go([self.mouse[0] - 28.0, self.mouse[1] - 28.0, 56.0, 56.0]); self.item = Some((what, m, None)); self.carried = false; self.grab = Grab::Item; }
    pub fn shell_menu(&mut self, items: Vec<Item>, acts: Acts, r: Rect, at: bool) { self.menu.acts = acts; let th = self.theme; let o = self.head_of(rect(r.x, r.y, r.w.max(1.0), r.h.max(1.0))); self.menu.open(items, r, at, MenuFor::Shell, th, o); }

    // ---- hands
    /// How the window under the pointer lies.
    pub fn fit_here(&self) -> Option<Fit> { self.under(self.mouse[0], self.mouse[1]).map(|i| self.wins[i].fit) }
    pub fn under(&self, x: f32, y: f32) -> Option<usize> { if self.mission_on || self.setup.is_some() || self.lock.on { return None; } self.wins.iter().rposition(|w| w.seen() && !w.little_at.on() && w.space == self.space && { let m = if w.fit == Fit::Free && !w.spec.fixed { 5.0 } else { 0.0 }; w.now().inset(-m).has(x, y) || w.way.as_ref().is_some_and(|v| v.pops.iter().any(|l| l.dst.shift(w.r.x, w.r.y + w.top()).has(x, y))) }) }
    fn z_order(&self) -> [Z; 15] { [Z::Off, Z::Setup, Z::Lock, Z::Shot, Z::Menu, Z::Spot, Z::Control, Z::Petal, Z::Miria, Z::Notes, Z::Toast, Z::About, Z::Pad, Z::Fold, Z::Widgets] }
    /// Which part of the board lies here?
    fn part(&self, x: f32, y: f32) -> Option<Z> {
        for z in self.z_order() { let hit = match z { Z::Off => self.off.pane.shown, Z::Setup => self.setup.is_some(), Z::Lock => self.lock.on, Z::Menu => self.menu.any(), Z::Spot => self.spot.pane.shown, Z::Control => self.control.has(x, y), Z::Petal => self.petal.pane.has(x, y), Z::Notes => self.notes.pane.has(x, y), Z::Miria => self.miria.pane.has(x, y), Z::Toast => self.notes.toasts.iter().any(|n| n.pane.has(x, y)), Z::Shot => self.shot.on(), Z::Pad => self.pad.pane.shown, Z::About => self.about.shown, Z::Fold => self.fold.pane.has(x, y), Z::Widgets | Z::Desk => false }; if hit { return Some(z); } } None
    }
    fn pane(&mut self, z: Z, x: f32, y: f32) -> Option<&mut Pane> { Some(match z { Z::Off => &mut self.off.pane, Z::Setup => &mut self.setup.as_mut()?.pane, Z::Lock => &mut self.lock.pane, Z::Spot => &mut self.spot.pane, Z::Control => &mut self.control, Z::Petal => &mut self.petal.pane, Z::Notes => &mut self.notes.pane, Z::Miria => &mut self.miria.pane, Z::Shot => &mut self.shot.pane, Z::Pad => &mut self.pad.pane, Z::About => &mut self.about, Z::Widgets => &mut self.widgets.pane, Z::Desk => &mut self.desk.pane, Z::Fold => &mut self.fold.pane, Z::Toast => &mut self.notes.toasts.iter_mut().find(|n| n.pane.has(x, y) || n.pane.ui.grabbed())?.pane, Z::Menu => return None }) }

    pub fn input(&mut self, i: In) {
        if self.only_wakes(&i) { return; } self.idle = 0.0; self.dozed = false;
        if let In::Button(0, true) = i { let [x, y] = self.mouse; if let Some(w) = self.under(x, y).map(|i| &self.wins[i]) { let r = w.now(); if matches!(w.owner, Owner::Way(_)) && y - r.y < 48.0 && (x - r.x < 110.0 || r.right() - x < 110.0) { self.shutting = (w.id, self.now); } } }
        if self.parts_touch(&i) { return; }
        // (a pointer that only passes changes nothing by itself: what lights up under it says so)
        self.dirty |= !matches!(i, In::Move(..)) || self.grab != Grab::None || self.mission_on || self.mission.moving || self.shot.picks() || self.setup.is_some() || self.item.is_some() || self.pulled.is_some(); if self.saver.on { let near = if let In::Move(x, y) = i { (x - self.mouse[0]).hypot(y - self.mouse[1]) < 3.0 } else { false }; if !near { self.saver_end(); } return; }
        match i { In::Move(x, y) => { let (x, y) = crate::heads::onto(&self.heads(), x, y); self.eyes_moved(x, y); self.moved(x, y) } In::Button(b, true) => self.down(b), In::Button(b, false) => self.up(b), In::Wheel(x, y, s) => self.wheel(x, y, s), In::WheelEnd => self.wheel_end(), In::Key(k, d) => { self.key(k, d); } In::Swipe(n, x, y, end) => self.swiped(n, x, y, end) }
    }
    fn moved(&mut self, x: f32, y: f32) {
        self.mouse = [x, y]; if let Some(s) = &mut self.super_down { *s = *s && self.grab == Grab::None; } let px = self.scale; let q = |v: f32| (v * px).round() / px;
        match self.grab {
            Grab::Move { id, dx, dy, from, on } => {
                if !on && (x - from[0]).hypot(y - from[1]) < 4.0 { return; } let l = self.heads(); let (x0, w0) = (l.iter().map(|h| h.x).fold(0.0, f32::min), l.iter().map(|h| h.right()).fold(0.0, f32::max)); let a = self.work_in(self.head_at(x, y)); let zones = self.zone(x, y); let Some(w) = self.win(id) else { return };
                if !on { w.lift.set(1.0); if w.fit != Fit::Free { let o = w.old.take().unwrap_or(w.r); let k = ((x - w.r.x) / w.r.w).clamp(0.0, 1.0); let r = rect(q(x - o.w * k), q(y - dy.min(40.0)), o.w, o.h); w.fit = Fit::Free; w.r = r; w.at.go_with(r.arr(), Spring::new(0.26, 0.8)); let (ndx, ndy) = (x - r.x, y - r.y); self.grab = Grab::Move { id, dx: ndx, dy: ndy, from, on: true }; self.resized(id); return; } self.grab = Grab::Move { id, dx, dy, from, on: true }; }
                let Some(w) = self.win(id) else { return }; let r = rect(q((x - dx).clamp(x0 + 60.0 - w.r.w, w0 - 60.0)), q((y - dy).max(a.y)), w.r.w, w.r.h); if w.at.moving && w.at.to[2] == r.w && w.at.x[2] != r.w { w.r = r; w.at.go(r.arr()); } else { w.put(r); }
                if zones.map(|z| z.1) != self.snap.map(|z| z.1) { if let Some((r, _)) = zones { if self.snap.is_none() { let f = self.wins.iter().find(|w| w.id == id).map_or(r, |w| w.r); self.ghost.jump(f.zoom(0.96).arr()); } self.ghost.go(r.arr()); } self.ghost_a.set(zones.is_some() as u8 as f32); self.snap = zones; }
            }
            Grab::Size { id, edge, r, from } => {
                let a = self.work_in(self.head_at(x, y)); let Some(w) = self.win(id) else { return }; let (mw, mh) = (w.spec.min_w.max(220.0), w.spec.min_h.max(120.0)); let (dx, dy) = (x - from[0], y - from[1]); let (mut l, mut t, mut rr, mut b) = (r.x, r.y, r.right(), r.bottom());
                if edge & 1 != 0 { l = (l + dx).min(rr - mw); } if edge & 2 != 0 { rr = (rr + dx).max(l + mw); } if edge & 4 != 0 { t = (t + dy).min(b - mh).max(a.y); } if edge & 8 != 0 { b = (b + dy).max(t + mh); } let n = rect(q(l), q(t), q(rr) - q(l), q(b) - q(t)); w.fit = Fit::Free; w.put(n); self.resized(id);
            }
            Grab::In(id) => if let Some(w) = self.win(id) { if let (Owner::Way(_), t) = (w.owner, w.top()) { let (a, b) = (x - w.r.x, y - w.r.y - t); let i = w.id; self.way_point(i, a, b); } else { let (a, b) = (x - w.r.x, y - w.r.y); w.ui.moved(a, b); } },
            Grab::Top(z) => if z == Z::Widgets && self.widget_drag(x, y) {} else if let Some(p) = self.pane(z, x, y) { let (a, b) = (x - p.r.x, y - p.r.y); p.ui.moved(a, b); if z == Z::Toast { self.notes.drag(x, y); } },
            Grab::Item => { if let Some(i) = &mut self.item { i.1.go_with([x - 28.0, y - 28.0, 56.0, 56.0], Spring::TRACK); } if self.over_petal(x, y) && !self.petal.pane.shown && self.conf.petal != "never" { self.petal_open(vec![]); } if self.petal.pane.has(x, y) { let r = self.petal.pane.r; self.petal.pane.ui.drag_over(x - r.x, y - r.y); return; } let u = self.under(x, y); if !self.carried && u.is_some_and(|i| matches!(self.wins[i].owner, Owner::Way(_))) { if let Some(i) = self.item.as_ref().filter(|i| !crate::goods::files(&i.0).is_empty()) { self.ways.push(WayOut::Carry(i.0.clone())); self.carried = true; } } if self.carried { self.ways.push(WayOut::CarryAt); } for (k, w) in self.wins.iter_mut().enumerate() { if Some(k) == u { let (a, b) = (x - w.r.x, y - w.r.y); w.ui.drag_over(a, b); } } if u.is_none() { self.desk_over(x, y); } else { self.desk_over(-1.0, -1.0); } }
            Grab::Dock(..) => self.dock_drag(x, y), Grab::Desk => self.desk_drag(x, y), Grab::Shot => self.shot_move(x, y), Grab::Lights(id, _) => { let h = self.held; if let Some(w) = self.win(id) { w.hold.2.reach(x - h[0], y - h[1], 4.0); } self.dirty = true; }
            Grab::None => self.hover(x, y),
        }
        self.cursor = self.pointer();
    }
    fn hover(&mut self, x: f32, y: f32) { self.aside_moved(x, y);
        if self.menu.any() { self.menu.moved(x, y); if y < crate::bar::H && self.on_main(x, y) { self.bar_moved(x, y); } return; } let z = self.part(x, y);
        for k in self.z_order() { if Some(k) == z || (k == Z::Toast && z.is_none()) { continue; } if k == Z::Toast { for n in &mut self.notes.toasts { n.pane.ui.leave(); } continue; } if let Some(p) = self.pane(k, x, y) { p.ui.leave(); } }
        if let Some(z) = z { self.bar.hot = None; self.dock.leave(); for w in &mut self.wins { w.ui.leave(); w.lights.set(0.0); } if z == Z::Toast { self.notes.hold(); } if let Some(p) = self.pane(z, x, y) { let (a, b) = (x - p.r.x, y - p.r.y); p.ui.moved(a, b); } if z == Z::Shot { self.shot_move(x, y); } return; }
        let here = self.on_main(x, y); if here { self.bar_moved(x, y); } else { self.bar.hot = None; self.dock.leave(); } let on_dock = here && self.dock_moved(x, y); let u = if on_dock || here && y < crate::bar::H { None } else { self.under(x, y) }; let mut way = None;
        for (i, w) in self.wins.iter_mut().enumerate() { if Some(i) == u { let (a, b) = (x - w.r.x, y - w.r.y); let hot = w.lights_at(a, b).is_some(); w.lights.set(hot as u8 as f32); if let Owner::Way(_) = w.owner { way = Some((w.id, a, b - w.top())); } else if edge_of(w, x, y) == 0 { w.ui.moved(a, b); } else { w.ui.leave(); } } else { w.ui.leave(); w.lights.set(0.0); } }
        match way { Some((i, a, b)) => self.way_point(i, a, b), None => self.ways.push(WayOut::Leave) } if u.is_none() && !on_dock && self.desk.writes() { let p = &mut self.desk.pane; let (a, b) = (x - p.r.x, y - p.r.y); p.ui.moved(a, b); } if u.is_none() && !on_dock { let p = &mut self.widgets.pane; let (a, b) = (x - p.r.x, y - p.r.y); p.ui.moved(a, b); }
    }
    /// A program that draws its own frame has been taken by it.
    pub fn way_move(&mut self, id: u32) { let [x, y] = self.mouse; if let Some(w) = self.win(id) { let r = w.r; self.grab = Grab::Move { id, dx: x - r.x, dy: y - r.y, from: [x, y], on: false }; } }
    pub fn way_size(&mut self, id: u32, edge: u8) { let from = self.mouse; if let Some(w) = self.win(id) { let r = w.r; if edge != 0 { self.grab = Grab::Size { id, edge, r, from }; } } }
    fn way_point(&mut self, id: u32, x: f32, y: f32) { let (x, y) = self.win(id).and_then(|w| w.seat()).map_or((x, y), |(k, a, b)| ((x - a) / k, (y - b) / k)); if let Some((Owner::Way(n), over)) = self.win(id).map(|w| (w.owner, w.way.as_ref().is_some_and(|v| !v.pops.is_empty()))) { if y >= 0.0 || over || self.grab == Grab::In(id) { self.ways.push(WayOut::Pointer(n, x, y)); } } }
    fn zone(&self, x: f32, y: f32) -> Option<(Rect, Fit)> {
        let o = self.head_at(x, y); let a = self.work_in(o); let e = 14.0; let c = 110.0; let (l, r, t, b) = (x < o.x + e, x > o.right() - e, y < a.y + 4.0, y > o.bottom() - e); let f = if l { if y < c + a.y { Fit::TopLeft } else if y > o.bottom() - c { Fit::BottomLeft } else { Fit::Left } } else if r { if y < c + a.y { Fit::TopRight } else if y > o.bottom() - c { Fit::BottomRight } else { Fit::Right } } else if t { Fit::All } else { let _ = b; return None };
        let g = 8.0; let (hw, hh) = ((a.w - 3.0 * g) / 2.0, (a.h - 3.0 * g) / 2.0); Some((match f { Fit::Left => rect(a.x + g, a.y + g, hw, a.h - 2.0 * g), Fit::Right => rect(a.x + 2.0 * g + hw, a.y + g, hw, a.h - 2.0 * g), Fit::TopLeft => rect(a.x + g, a.y + g, hw, hh), Fit::TopRight => rect(a.x + 2.0 * g + hw, a.y + g, hw, hh), Fit::BottomLeft => rect(a.x + g, a.y + 2.0 * g + hh, hw, hh), Fit::BottomRight => rect(a.x + 2.0 * g + hw, a.y + 2.0 * g + hh, hw, hh), _ => rect(a.x + g, a.y + g, a.w - 2.0 * g, a.h - 2.0 * g) }, f))
    }
    fn down(&mut self, b: u8) {
        let [x, y] = self.mouse; if self.grab != Grab::None { return; } self.pen.other(); if self.dict.has(x, y) { self.dictate(false); return; } if self.pen.has(x, y) { self.pen_pick(x, y); return; } self.pen_stop(); self.ways.push(WayOut::Press); if self.desk.writes() && self.under(x, y).is_some() { self.desk_focus(false); }
        self.fold.shut = self.fold.pane.shown && !self.menu.any() && self.part(x, y) != Some(Z::Fold); if self.fold.shut { self.fold.pane.show(false); self.stale = true; }
        if self.menu.any() { if self.on_main(x, y) && y < crate::bar::H && self.bar_down(x, y, b) { return; } if !self.menu.down(x, y) { self.menu.close(); self.bar.open = None; self.stale = true; } return; }
        // (the search takes every press, but not those on the signs of the bar)
        if y < crate::bar::H && self.part(x, y) == Some(Z::Spot) && self.bar_down(x, y, b) { return; }
        if let Some(z) = self.part(x, y) { let sh = self.mods[3]; if z == Z::Shot && self.shot_down(x, y) { self.grab = Grab::Shot; return; } if z == Z::Lock { self.lock_wake(); } if let Some(p) = self.pane(z, x, y) { let (a, c) = (x - p.r.x, y - p.r.y); let hit = p.ui.over_any(a, c); p.ui.down(a, c, b, sh); self.grab = Grab::Top(z); if !hit { match z { Z::Spot => self.spot.hide(), Z::Pad => self.toggle(P::Pad), Z::About => self.no(), _ => {} } } } if z == Z::Toast { self.notes.grab(x, y); } return; }
        let here = self.on_main(x, y); if here && self.bar_down(x, y, b) { return; } if self.control.shown || self.petal.pane.shown || self.notes.pane.shown { self.control.show(false); self.petal.pane.show(false); self.notes.pane.show(false); self.stale = true; }
        if here && self.dock_down(x, y, b) { return; } if self.mission_on { self.mission_click(x, y); return; }
        if here && b == 0 && (self.aside.top || self.under(x, y).is_none()) && self.aside_down(x, y) { return; }
        let Some(i) = self.under(x, y) else { let p = &mut self.widgets.pane; let (a, c) = (x - p.r.x, y - p.r.y); if p.ui.over_any(a, c) { p.ui.down(a, c, b, false); self.grab = Grab::Top(Z::Widgets); if b != 1 || p.ui.menued { if b == 0 { self.widget_down(x, y); } return; } } if !(here && self.desk_down(x, y, b)) && b == 1 { self.desk_menu(); } return };
        let id = self.wins[i].id; self.raise(id); let sup = self.mods[2]; let sh = self.mods[3]; let now = self.now; let Some(w) = self.wins.iter_mut().find(|w| w.id == id) else { return }; let (a, c) = (x - w.r.x, y - w.r.y); let _ = &w;
        if b == 0 { if let Some(k) = w.lights_at(a, c) { w.hold.0 = k; w.hold.1.down(); self.grab = Grab::Lights(id, k); self.held = [x, y]; return; } }
        let e = edge_of(w, x, y); if b == 0 && e != 0 { self.grab = Grab::Size { id, edge: e, r: w.r, from: [x, y] }; return; }
        if b == 1 && !sup && (w.lights_at(a, c).is_some() || (c < w.top() || w.on_cloth(a, c))) { return self.win_menu(id); }
        if b == 1 && sup { self.grab = Grab::Size { id, edge: if a < w.r.w / 2.0 { 1 } else { 2 } | if c < w.r.h / 2.0 { 4 } else { 8 }, r: w.r, from: [x, y] }; return; }
        let way = matches!(w.owner, Owner::Way(_)); let title = if way { c < w.top() || w.on_cloth(a, c) } else { c < 52.0 && !w.ui.takes(a, c) || !w.ui.takes(a, c) && w.spec.bare };
        if b == 0 && (sup || title) { if !sup { w.ui.down(a, c, 9, false); w.ui.cancel(); } let twice = now - w.age as f64 * 0.0 - self.bar.last_title.0 < 0.4 && self.bar.last_title.1 == id; self.bar.last_title = (now, id); if twice && title && !w.spec.bare { self.bar.last_title.0 = -9.0; let f = w.fit; self.fit(id, if f == Fit::Free { Fit::All } else { Fit::Free }); return; } self.grab = Grab::Move { id, dx: a, dy: c, from: [x, y], on: false }; return; }
        if way { self.grab = Grab::In(id); self.ways.push(WayOut::Button(b, true)); } else { w.ui.down(a, c, b, sh); if b == 1 && !w.ui.menued { return self.win_menu(id); } self.grab = Grab::In(id); }
    }
    fn up(&mut self, b: u8) {
        let [x, y] = self.mouse; let g = std::mem::replace(&mut self.grab, Grab::None);
        match g {
            Grab::Move { id, on, .. } => { if let Some(w) = self.win(id) { w.lift.set(0.0); if !on && b == 0 { let (a, c) = (x - w.r.x, y - w.r.y); w.ui.tapped(a, c); } } if let (Some((_, f)), true) = (self.snap.take(), on) { self.snap_on = Some((x, y)); self.fit(id, f); } self.ghost_a.set(0.0); }
            Grab::Lights(id, k) => { let Some(w) = self.win(id) else { return }; w.hold.1.up(); w.hold.2.free(); if w.lights_at(x - w.r.x, y - w.r.y) == Some(k) { self.handle(Msg::Win(id, match k { 0 => W::Close, 1 => W::Min, _ => if self.mods[1] { W::Zoom } else { W::Full } })); } }
            Grab::In(id) => { let Some(w) = self.win(id) else { return }; if matches!(w.owner, Owner::Way(_)) { self.ways.push(WayOut::Button(b, false)); } else { let (a, c) = (x - w.r.x, y - w.r.y); w.ui.up(a, c); } }
            Grab::Top(z) => if z != Z::Widgets || !self.widget_up() { if z == Z::Toast { self.notes.release(x); } if let Some(p) = self.pane(z, x, y) { let (a, c) = (x - p.r.x, y - p.r.y); p.ui.up(a, c); } }
            Grab::Item => { let what = self.item.as_ref().map(|i| i.0.clone()).unwrap_or_default(); if std::mem::take(&mut self.carried) { let over = self.under(x, y).is_some_and(|i| matches!(self.wins[i].owner, Owner::Way(_))) && !self.over_petal(x, y) && !self.petal.pane.has(x, y); self.ways.push(WayOut::CarryEnd(over)); } self.let_go(x, y, &what); self.item = None; self.desk_dropped(); }
            Grab::Dock(..) => self.dock_up(x, y), Grab::Desk => self.desk_up(), Grab::Shot => self.shot_up(), Grab::Size { .. } | Grab::None => {}
        }
        let m = self.mouse; self.moved(m[0], m[1]);
    }
    fn wheel(&mut self, dx: f32, dy: f32, step: bool) {
        let [x, y] = self.mouse; if self.mods[2] && self.conf.zoom { if let Some(s) = &mut self.super_down { *s = false; } self.closer((-dy * if step { 0.004 } else { 0.006 }).exp()); return; } let (dx, dy) = if self.conf.natural { (dx, dy) } else { (-dx, -dy) }; if self.menu.any() { return; }
        if let Some(z) = self.part(x, y) { if z == Z::Toast { return; } if let Some(p) = self.pane(z, x, y) { let (a, b) = (x - p.r.x, y - p.r.y); p.ui.wheel(a, b, dx, dy, step); } return; }
        if y < crate::bar::H && self.on_main(x, y) { return; } if let Some(i) = self.under(x, y) { let w = &mut self.wins[i]; if matches!(w.owner, Owner::Way(_)) { self.ways.push(WayOut::Wheel(dx, dy, step)); } else { let (a, b) = (x - w.r.x, y - w.r.y); w.ui.wheel(a, b, dx, dy, step); } }
    }
    fn wheel_end(&mut self) { for w in &mut self.wins { w.ui.wheel_end(); } for z in self.z_order() { let [x, y] = self.mouse; if let Some(p) = self.pane(z, x, y) { p.ui.wheel_end(); } } self.ways.push(WayOut::Wheel(0.0, 0.0, false)); }
    /// Three fingers and more: up for all windows, sideways for the desktops.
    fn swiped(&mut self, n: u8, dx: f32, dy: f32, end: bool) {
        if self.setup.is_some() || self.lock.on { return; } let s = self.swipe.get_or_insert((0.0, 0.0)); s.0 += dx; s.1 += dy; let (x, y) = *s; let _ = n;
        if !end { if x.abs() > y.abs() { let k = (self.space as f32 - x / (self.w * 0.55)).clamp(-0.18, self.spaces as f32 - 0.82); self.space_x.snap(k); } else if !self.pad.pane.shown { let base = self.mission_on as u8 as f32; self.mission.snap((base - y / 260.0).clamp(0.0, 1.08)); } return; }
        self.swipe = None; if x.abs() > y.abs() { let t = if x < -70.0 { 1 } else if x > 70.0 { -1 } else { 0 }; let to = (self.space + t).clamp(0, self.spaces - 1); self.space_x.set(to as f32); self.go_space(to); } else if y < -80.0 && self.mission_on { self.toggle(P::Pad); } else { let on = if y < -80.0 { true } else if y > 80.0 { false } else { self.mission_on }; if on && !self.mission_on { self.close_panels(); self.mission_app = None; } self.mission_on = on; self.mission.set(on as u8 as f32); self.stale = true; }
    }
    pub fn pointer(&self) -> ui::Cursor { use ui::Cursor::{Arrow, Cross, Grabbing}; match self.grab { Grab::Move { on: true, .. } | Grab::Item => return Grabbing, Grab::Size { edge, .. } => return along(edge), _ => {} } let [x, y] = self.mouse; if self.shot.on() { return Cross; } if let Some(z) = self.part(x, y) { return match z { Z::Off => self.off.pane.ui.cursor(), Z::Setup => self.setup.as_ref().map_or(Arrow, |s| s.pane.ui.cursor()), Z::Lock => self.lock.pane.ui.cursor(), Z::Spot => self.spot.pane.ui.cursor(), Z::Pad => self.pad.pane.ui.cursor(), Z::Control => self.control.ui.cursor(), Z::Petal => self.petal.pane.ui.cursor(), Z::Notes => self.notes.pane.ui.cursor(), Z::Miria => self.miria.pane.ui.cursor(), _ => Arrow }; } match self.under(x, y) { Some(i) => { let w = &self.wins[i]; match edge_of(w, x, y) { 0 => w.ui.cursor(), e => along(e) } } None => Arrow } }

    fn key(&mut self, k: Key, down: bool) {
        self.pen_mods(&k, down);
        self.mods = [k.ctrl, k.alt, k.cmd && !k.ctrl || k.name == "super" && down, k.shift]; if k.name == "alt" && !down || k.name == "super" && !down { self.switcher_end(); }
        if k.name == "super" && self.conf.sticky { return; } if k.name == "super" { if down { if !k.repeat { self.super_down = Some(true); } } else if self.super_down.take() == Some(true) && self.free() { self.toggle(P::Spot); } return; }
        if down { if let Some(s) = &mut self.super_down { *s = false; } } if !down { return; }
        if self.eyes_key(&k) || self.pen_key(&k, false) { return; }
        if self.off.pane.shown { self.off_key(&k); return; } let c = k.combo(); if self.setup.is_some() { if k.name == "power" { self.off_open(true); return; } self.setup_key(&k); return; } if self.lock.on { if !matches!(k.name.as_str(), "volup" | "voldown" | "mute" | "lightup" | "lightdown" | "playpause" | "next" | "prev" | "power" | "sleep") || !self.media_key(&k.name) { self.lock_key(&k); } return; }
        if self.media_key(&k.name) { return; } let sup = self.mods[2];
        if self.shot.on() { self.shot_key(&k); return; } if self.menu.any() && !(sup && k.name == "l") { if self.menu.key(&k) { self.menu.close(); self.bar.open = None; self.stale = true; } return; }
        if (sup || k.alt) && k.name == "tab" { self.switcher_step(k.shift); return; } if self.switcher.on() { if k.name == "escape" { self.switcher.cancel(); } return; }
        if sup || k.alt { let a = self.active().map(|w| w.id); match (k.name.as_str(), sup) { ("space" | " ", _) => { self.toggle(P::Spot); return; } ("up", true) if k.alt => { if let Some(a) = self.active().map(|w| w.app.clone()) { self.show_app(&a); } return; } ("up", true) => { self.toggle(P::Mission); return; } ("`" | "\\" | "<" | ">", true) if !k.ctrl => { if let Some(a) = self.active().map(|w| w.app.clone()) { let n = self.wins.iter().filter(|w| w.app == a && w.seen() && w.space == self.space && !w.above).map(|w| w.id).collect::<Vec<_>>(); if n.len() > 1 { self.raise(if k.shift { n[n.len() - 2] } else { n[0] }); } } return; } ("d", true) if k.alt => { self.show_desk(); return; } ("left" | "right", true) if k.shift => { if let Some(a) = a { self.fit(a, if k.name == "left" { Fit::Left } else { Fit::Right }); } return; } ("left" | "right", true) if k.alt => { let s = self.space + if k.name == "left" { -1 } else { 1 }; self.go_space(s); return; } ("l", true) if !k.shift => { self.handle(Msg::Lock); return; } (".", true) => { self.signs_open(0); return; } ("d", true) if k.shift => { let on = !self.dict.on; self.dictate(on); return; } ("v", true) if k.shift && !k.ctrl => { self.signs_open(crate::signs::COPIED); return; } /* what the program in front has on these keys comes first (New Folder, New Project, …) */ ("n" | "c" | "a" | "r", true) if k.shift && !k.ctrl && !k.alt && self.free() && !self.desk.on && self.app_key(&c) => return, ("a", true) if k.shift => { self.toggle(P::Pad); return; } ("n", true) if k.shift => { self.start_with("stickies", "new"); return; } ("c", true) if k.shift && !k.ctrl => { self.shot_do(crate::shot::C::Pick); return; } ("r", true) if k.shift => { self.shot_do(if self.reel_on() { crate::shot::C::Stop } else { crate::shot::C::Film }); return; } ("f4", _) => { if let Some(a) = a { self.close_win(a); } return; } _ => {} } }
        match c.as_str() { "cmd+shift+3" => { self.shot_do(crate::shot::C::All); return; } "cmd+shift+4" => { self.shot_do(crate::shot::C::Area); return; } "cmd+shift+5" => { self.shot_do(crate::shot::C::Tools); return; } "shift+print" => { self.shot_do(crate::shot::C::Area); return; } "cmd+shift+s" if !(self.free() && !self.desk.on && self.app_key(&c)) => { self.shot_do(crate::shot::C::Area); return; } "cmd+shift+s" => return, "cmd+space" => { self.toggle(P::Spot); return; } "cmd+shift+space" => { self.toggle(P::Miria); return; } "f11" => { if let Some(a) = self.active().map(|w| w.id) { self.handle(Msg::Win(a, W::Full)); } return; } _ => {} }
        if self.dict.on && k.name == "escape" { self.dictate(false); return; }
        if self.spot.pane.shown { self.spot_key(&k); return; } if self.pad.pane.shown { if k.name == "escape" { self.toggle(P::Pad); } else { self.pad_key(&k); } return; } if self.mission_on && k.name == "escape" { self.set_mission(false); return; }
        if let Some(t) = self.notes.writes() { if k.name == "escape" { t.left = 0.0; self.near.reply = None; } else { t.left = 60.0; t.pane.ui.key(&k); } self.stale = true; return; }
        if self.about.shown && k.name == "escape" { self.no(); return; } if self.asks() { self.about.ui.key(&k); return; } if self.miria.pane.shown && (self.miria.pane.ui.focus != 0) && self.miria.keys { if k.name == "escape" { self.miria_open(false); } else { self.miria.pane.ui.key(&k); } return; }
        if self.petal.pane.shown { if k.name == "escape" { self.close_panels(); return; } if self.petal.pane.ui.key(&k) { return; } } if self.fold.pane.shown && k.name == "escape" { self.fold.pane.show(false); return; } if (self.control.shown || self.notes.pane.shown) && k.name == "escape" { if self.page != 0 { self.page = 0; } else { self.close_panels(); } self.stale = true; return; } if self.control.shown && self.control.ui.key(&k) { return; } if self.notes.pane.shown && self.notes.pane.ui.writes() && self.notes.pane.ui.key(&k) { return; }
        if (self.desk.on || self.top().is_none()) && self.desk_key(&k, &c) || self.desk.on { return; } let Some(i) = self.top() else { return }; let id = self.wins[i].id; let w = &mut self.wins[i]; if matches!(w.owner, Owner::Way(_)) { /* (what everybody can do with a window, also with that of a program that draws itself) */ if sup && !k.shift && !k.alt { match k.name.as_str() { "q" => { let a = self.wins[i].app.clone(); self.handle(Msg::Quit(a)) } "w" => self.close_win(id), "m" => self.minimize(id), _ => {} } } return; } if w.ui.key(&k) { return; }
        if self.app_key(&c) { return; } match c.as_str() { "cmd+w" => self.close_win(id), "cmd+m" => self.minimize(id), "cmd+q" => { let a = self.wins[i].app.clone(); self.handle(Msg::Quit(a)) } "cmd+," => self.open_app("settings"), "menu" | "shift+f10" => self.down(1), "escape" => { if self.wins[i].fit == Fit::Full { self.fit(id, Fit::Free); } } _ => {} }
    }
    /// A window of ours wants a password: what is written belongs there and nowhere else.
    fn asks(&self) -> bool { self.about.shown && matches!(self.dialog.as_ref().and_then(|d| d.go.as_deref()), Some(Msg::Rights(_))) }
    /// Keys go to a program that draws itself (it gets them as they are).
    pub fn key_for_way(&self) -> Option<u32> { if !self.free() || self.asks() || self.off.pane.shown || self.menu.any() || self.spot.pane.shown || self.pad.pane.shown || self.mission_on || self.shot.on() || self.switcher.on() || self.miria.pane.shown && self.miria.keys { return None; } match self.active()?.owner { Owner::Way(n) => Some(n), _ => None } }
    pub fn free(&self) -> bool { self.setup.is_none() && !self.lock.on }
    fn media_key(&mut self, n: &str) -> bool {
        match n { "volup" | "voldown" => { let v = (self.host.sys.volume + if n == "volup" { 0.0625 } else { -0.0625 }).clamp(0.0, self.conf.loudest()); self.host.volume(v); self.osd.show("speaker-high.fill", v / self.conf.loudest()); } "mute" => { self.host.mute(); let v = if self.host.sys.mute { 0.0 } else { self.host.sys.volume / self.conf.loudest() }; self.osd.show(if self.host.sys.mute { "speaker-x.fill" } else { "speaker-high.fill" }, v); } "lightup" | "lightdown" => { let v = (self.host.sys.light + if n == "lightup" { 0.0625 } else { -0.0625 }).clamp(0.03, 1.0); self.host.light(v); self.osd.show("sun.fill", v); } "playpause" => self.media("play"), "next" => self.media("next"), "prev" => self.media("prev"), "power" => self.power_key(), "sleep" => self.set_power("sleep"), "print" => self.shot_do(crate::shot::C::All), "display" => self.screens_next(), "micmute" => { let off = self.host.mic_mute(); self.osd.show(if off { "microphone-slash.fill" } else { "microphone.fill" }, if off { 0.0 } else { self.host.sys.mic }); } "kbdup" | "kbddown" | "kbdlight" => { let v = self.host.key_light(match n { "kbdup" => 0.25, "kbddown" => -0.25, _ => 0.0 }); self.osd.show("keyboard.fill", v); } "airplane" => { let on = !self.host.sys.wifi; self.host.wifi(on); self.osd.show(if on { "wifi-high.fill" } else { "airplane-tilt" }, on as u8 as f32); } _ => return false }
        self.stale = true; true
    }

    // ---- light
    /// Draw. Returns where the screen is new.
    /// What the graphics card held is gone: everything once more.
    pub fn anew(&mut self) { self.rend.forget(); self.last = Default::default(); if self.wall.place() != gfx::image::HERE { self.wall_name.clear(); self.wallpaper(); } self.screen = Image::bare(self.screen.w, self.screen.h); for w in &mut self.wins { w.anew(); } self.sides_anew(); self.dirty = true; }
    pub fn frame(&mut self) -> Region { self.owed = false; let mut r = self.frame_(); for q in std::mem::take(&mut self.missed).0 { r.add(q); } r }
    fn frame_(&mut self) -> Region {
        if !self.dirty && self.wet && !self.last.items.is_empty() { return self.wetted(); } self.wet = false;
        self.dirty = false; let (scale, theme) = (self.scale, self.theme); let near = self.space_x.moving || self.mission_on || self.mission.val() > 0.0; let space = self.space; for w in &mut self.wins { if (w.seen() || w.down.moving || w.open.moving) && (near || w.above || w.space == space) { w.paint(scale, theme); } }
        let mut c = Rec::fast(self.screen.w, self.screen.h, scale); let full = rect(0.0, 0.0, self.w, self.h); c.save(); if self.eyes.near() { c.zoom(self.eyes.zoom.val(), self.mouse[0], self.mouse[1]); } c.image(&self.wall, None, full, 0.0, None); if let Some((o, a)) = &self.wall_old { if o.w > 1 { let (o, k) = (o.clone(), 1.0 - a.val()); c.with(|c| { c.fade(k); c.image(&o, None, full, 0.0, None); }); } }
        let m = self.mission.val(); let covered = self.covered();
        if !covered {
            if m < 0.98 { c.with(|c| { c.fade(1.0 - m.clamp(0.0, 1.0)); self.widgets.pane.draw(c); self.desk_draw(c); }); } if m > 0.004 { let k = m.clamp(0.0, 1.0); c.fill(full, 0.0, if theme.dark { black(0.34 * k) } else { white(0.40 * k) }); }
            self.ghost_draw(&mut c);
            let slots = self.mission_slots(); let full_on = self.full_here();
            let late = self.aside.top && m < 0.01; for i in 0..self.wins.len() { if !self.wins[i].ready || late && self.wins[i].little_at.on() { continue; } let slot = slots.iter().find(|s| s.0 == self.wins[i].id).map(|s| s.1); self.draw_win(&mut c, i, slot, 0); if m < 0.01 && self.top() != Some(i) && !self.wins[i].little_at.on() { self.pops_draw(&mut c, i); } }
            if late { for i in 0..self.wins.len() { if self.wins[i].ready && self.wins[i].little_at.on() { self.draw_win(&mut c, i, None, 0); } } }
            self.aside_draw(&mut c); self.mission_draw(&mut c); self.pad_draw(&mut c); self.fold.pane.draw(&mut c); let hide = full_on && !self.mission_on; self.dock_draw(&mut c, hide); self.bar_draw(&mut c, hide); if m < 0.01 { if let Some(i) = self.top() { self.pops_draw(&mut c, i); } } self.miria_draw(&mut c); self.about.draw(&mut c); self.control.draw(&mut c); self.petal.pane.draw(&mut c); self.notes.pane.draw(&mut c); for n in &mut self.notes.toasts { n.pane.draw(&mut c); } self.spot.pane.draw(&mut c); self.menu.draw(&mut c); self.switcher_draw(&mut c); self.osd.draw(&mut c, theme, self.w); self.dict_draw(&mut c); self.pen_draw(&mut c);
            self.carried_draw(&mut c); self.tip_draw(&mut c);
        }
        self.saver_draw(&mut c); self.lock_draw(&mut c); if self.lock.on { self.osd.draw(&mut c, theme, self.w); } if let Some(s) = &mut self.setup { s.draw(&mut c, &self.wall, self.w, self.h); } self.parts_draw(&mut c); self.shot_draw(&mut c); self.off_draw(&mut c);
        let n = self.night.val(); if n > 0.004 { c.fill(full, 0.0, hex(0xff8a1f).with_a(0.17 * n.clamp(0.0, 1.0))); } let v = self.veil.val().max(self.rest.veil()); if v > 0.002 { c.fill(full, 0.0, black(v.clamp(0.0, 1.0))); } c.restore(); self.eyes_draw(&mut c);
        let also: Vec<(u64, Region)> = self.wins.iter_mut().filter(|w| !w.damage.is_empty()).filter_map(|w| { let d = std::mem::take(&mut w.damage); w.img.as_ref().map(|i| (i.id, d)) }).collect();
        let mut also = also; for w in &mut self.wins { if let Some(v) = &mut w.way { also.append(&mut v.damage); } }
        let r = self.rend.draw(&c.list, &self.screen, &also, false); self.sides_draw(&also); self.drawn = self.rend.drawn; if self.wall.place() == gfx::image::HERE && self.wall_fine.is_none() { self.wall.rest(); } #[cfg(target_os = "macos")] if std::env::var_os("ASTRA_CHECK").is_some() { self.check(&c.list); } self.last = c.list; for c in &mut self.cast.0 { c.fresh = true; } if let Some(x) = &mut self.shot.reel { x.fresh = true; x.wait = x.wait.saturating_sub(1); } r
    }
    /// Where a window would go if it were let go of here.
    pub fn ghost_draw(&self, c: &mut Rec) {
        let theme = self.theme;
            if self.ghost_a.val() > 0.01 { let (r, a) = (Rect::from(self.ghost.x), self.ghost_a.val().clamp(0.0, 1.0)); let l = theme.look(ui::Glass::Thin); let keep = c.fluid; c.fluid = self.ghost.moving; c.with(|c| { c.fade(a); c.glass(r, [RADIUS; 4], l); c.fill(r, RADIUS, theme.accent.fade(0.16)); c.ring(r, RADIUS, 1.5, theme.accent.fade(0.7)); }); c.fluid = keep; }
    }
    /// What hangs on the pointer.
    pub fn carried_draw(&self, c: &mut Rec) {
        let theme = self.theme;
            if let Some((i, w, h)) = &self.pulled { let z = (160.0 / w.max(*h)).min(1.0); c.image(i, None, rect(self.mouse[0] + 10.0, self.mouse[1] + 10.0, w * z, h * z), 6.0, None); }
            if let Some((what, m, _)) = &self.item { let r = Rect::from(m.x); let l: Vec<&str> = what.lines().collect(); let one = l.first().copied().unwrap_or(what); let n = if l.len() > 1 { tf("{} items", &l.len().to_string()) } else { one.rsplit('/').next().unwrap_or(one).to_string() }; c.fluid = true; for (k, f) in l.iter().take(3).enumerate().rev() { let r = r.shift(k as f32 * 5.0, k as f32 * -5.0); let i = self.file_icon(f); if let Ok(i) = gfx::assets::fetch(&i, 112.0) { let z = (r.w / i.w as f32).min(r.h / i.h as f32); let q = r.mid(i.w as f32 * z, i.h as f32 * z); c.shadow(q, 10.0, 12.0, 6.0, black(0.36), false); c.image(&i, None, q, 6.0, None); } } let t = gfx::text(&n, &gfx::Style::new(12.0, 500), &gfx::Lay { width: 140.0, align: gfx::Align::Center, lines: 1 }); c.fill(rect(r.cx() - t.w / 2.0 - 8.0, r.bottom() + 4.0, t.w + 16.0, 20.0), 8.0, theme.accent); c.text(&t, r.cx() - 70.0, r.bottom() + 14.0 - t.h / 2.0, theme.accent.ink()); c.fluid = false; }
    }
    pub fn tip_draw(&self, c: &mut Rec) {
        let theme = self.theme;
            if let Some((s, r, a)) = &self.tip { let o = self.head_of(*r); let k = a.val().clamp(0.0, 1.0); let t = gfx::text(s, &gfx::Style::new(12.0, 500), &gfx::Lay { width: 260.0, ..Default::default() }); let (w, h) = (t.w + 18.0, t.h + 10.0); let x = (r.cx() - w / 2.0).clamp(o.x + 6.0, o.right() - w - 6.0); let y = if r.bottom() + 8.0 + h > o.bottom() { r.y - h - 8.0 } else { r.bottom() + 8.0 }; let b = rect(x, y, w, h); let l = theme.look(ui::Glass::Menu); c.with(|c| { c.fade(k); c.glass(b, [9.0; 4], l); c.shadow(b, 9.0, 8.0, 3.0, black(0.3), true); c.ring(b, 9.0, 1.0, theme.rim()); c.text(&t, x + 9.0, y + 5.0, theme.tone(ui::Tone::Text)); }); }
    }
    /// The night light, and the dark.
    pub fn veils(&self) -> (f32, f32) { (0.17 * self.night.val().clamp(0.0, 1.0), self.veil.val().max(self.rest.veil()).clamp(0.0, 1.0)) }
    fn covered(&self) -> bool { self.lock.cover() >= 0.999 || self.saver.covers() || self.setup.as_ref().is_some_and(|s| s.covers()) }
    /// Can anything of this window be seen? A program nobody sees need not draw sixty times a second.
    pub fn sees(&self, id: u32) -> bool {
        if self.covered() { return false; } if self.mission_on || self.mission.moving || self.space_x.moving { return true; }
        let Some(n) = self.wins.iter().position(|w| w.id == id) else { return false }; let w = &self.wins[n]; if w.down.moving || w.open.moving { return true; } if !w.seen() || w.space != self.space { return false; }
        let r = w.now(); !self.wins[n + 1..].iter().any(|o| o.seen() && o.space == self.space && !(o.at.moving || o.open.moving || o.down.moving || o.lift.moving) && o.behind.is_empty() && o.way.as_ref().is_none_or(|v| v.mist.is_empty()) && (o.way.is_none() || o.fit != Fit::Free) && { let q = o.now(); q.x <= r.x && q.y <= r.y && q.right() >= r.right() && q.bottom() >= r.bottom() })
    }
    /// Programs have drawn something, and nothing else is another than before: the same list once more.
    /// What a program drew may go to the screen as it is: whose it is (Image::tag). Only while nothing of ours changes.
    pub fn sole(&self) -> Option<u64> { if self.dirty || !self.wet || !self.sides.is_empty() || self.shot.reel.is_some() || self.casts() || self.shot.pick.busy() { return None; } self.last.sole(self.screen.w, self.screen.h).map(|i| i.tag()) }
    /// It did: our own picture is behind by that much, until somebody wants to see it.
    pub fn passed(&mut self) { self.wet = false; self.owed = true; }
    /// Our own picture shows what the screen does.
    pub fn settle(&mut self) { if std::mem::take(&mut self.owed) { self.wet = true; let r = self.frame(); for r in r.0 { self.missed.add(r); } } }
    fn wetted(&mut self) -> Region {
        self.wet = false; let mut also: Vec<(u64, Region)> = vec![]; let mut new: Vec<Arc<Image>> = vec![];
        for v in self.wins.iter_mut().filter_map(|w| w.way.as_mut()) { if v.damage.is_empty() { continue; } also.append(&mut v.damage); new.extend(v.layers.iter().chain(&v.pops).map(|l| l.img.clone())); } if also.is_empty() { return Region::default(); }
        // (programs that draw with the card show another of their pictures each time)
        crate::heads::swap(&mut self.last, &new); self.sides_wetted(&also, &new);
        let r = self.rend.draw(&self.last, &self.screen, &also, false); self.drawn = self.rend.drawn; for c in &mut self.cast.0 { c.fresh = true; } if let Some(x) = &mut self.shot.reel { x.fresh = true; x.wait = x.wait.saturating_sub(1); } r
    }
    /// Is the picture, of which only what changed was drawn, the same as a new one? (tools: ASTRA_CHECK)
    #[cfg(target_os = "macos")]
    fn check(&self, l: &gfx::List) {
        let new = Image::new(self.screen.w, self.screen.h); Renderer::fast().draw(l, &new, &[], false); gfx::gl::done(true); let (a, b) = (self.screen.px(), new.px()); let (mut n, mut worst, mut at) = (0, 0, [i32::MAX, i32::MAX, 0, 0]);
        for (i, (p, q)) in a.iter().zip(b).enumerate() { if p == q { continue; } let d = (0..3).map(|s| (p >> (s * 8) & 255).abs_diff(q >> (s * 8) & 255)).max().unwrap(); if d < 10 { continue; } n += 1; worst = worst.max(d); let (x, y) = (i as i32 % self.screen.w, i as i32 / self.screen.w); at = [at[0].min(x), at[1].min(y), at[2].max(x), at[3].max(y)]; }
        if n > 0 { eprintln!("{:.2} s: {n} pixels are old, up to {worst}, within {at:?}", self.now); }
    }
    /// Menus of programs that draw themselves: those of the window in front are above everything else on the desktop, those of the others stay with their window.
    pub fn pops_draw(&self, c: &mut Rec, i: usize) { let w = &self.wins[i]; let Some(v) = w.way.as_ref().filter(|v| !v.pops.is_empty() && w.space == self.space && w.seen() && w.open.val() > 0.6) else { return }; let r = w.now(); let keep = c.fluid; c.fluid = w.at.moving; for (q, z) in &v.fog { c.glass(q.shift(r.x, r.y + w.top()), [*z; 4], mist(&self.theme, 1.0)); } for l in &v.pops { c.image(&l.img, Some(l.src), l.dst.shift(r.x, r.y + w.top()), 0.0, None); } c.fluid = keep; }
    /// A picture from another program that one of our windows shows.
    pub fn live(&mut self, name: &str) -> Option<[f32; 2]> { self.dirty = true; self.wins.iter_mut().filter(|w| w.way.is_none()).find_map(|w| w.ui.live(name)) }
    pub fn on_pops(&self, x: f32, y: f32) -> bool { self.active().is_some_and(|w| w.space == self.space && w.seen() && w.way.as_ref().is_some_and(|v| { let r = w.now(); v.pops.iter().any(|l| l.dst.shift(r.x, r.y + w.top()).has(x, y)) })) }
    pub fn draw_win(&mut self, c: &mut Rec, i: usize, slot: Option<Rect>, head: usize) {
        let m = self.mission.val(); let off = if self.wins[i].above && m < 0.01 { 0.0 } else { (self.wins[i].space as f32 - self.space_x.val()) * (self.heads()[head].w + 40.0) }; if off != 0.0 && (off.abs() > self.heads()[head].w + 30.0 || !self.sides.is_empty() && self.head_no(self.wins[i].r) != head) && m < 0.01 { return; }
        let theme = self.theme; let dock = self.dock.place_of(&self.wins[i]); let hot = self.aside.over.as_ref() == Some(&self.wins[i].app); let full = self.full_here(); let front = self.active().map(|w| w.id) == Some(self.wins[i].id); let away = self.aside_off(); let w = &mut self.wins[i]; let img = w.img.clone(); if img.is_none() && w.way.is_none() { return; }
        let (o, d) = (w.open.val(), w.down.val()); if d > 0.995 && !w.down.moving { return; } let mut a = (o * 1.7).clamp(0.0, 1.0); if m > 0.0005 && self.mission_app.as_ref().is_some_and(|x| *x != w.app) { a *= (1.0 - m * 1.4).max(0.0); if a < 0.004 { return; } } let mut r = w.now(); if w.at.moving { let d = sysanim::drop([w.at.v[0], w.at.v[1]], r.w, r.h, (r.w.min(r.h) * 0.045).min(26.0)); r = rect(r.x + d[0], r.y + d[1], d[2], d[3]); } let q = if w.dying { 0.93 + 0.07 * o } else { 0.8 + 0.2 * o }; let mut fluid = w.at.moving || w.lift.moving;
        if (q - 1.0).abs() > 0.0005 { r = r.zoom(q); fluid = true; } let l = w.lift.val(); if l > 0.001 { r = r.zoom(1.0 + 0.008 * l); fluid = true; } if off != 0.0 { r = r.shift(off, 0.0); } let e = w.little_at.k.val(); if e > 0.0005 { let s = Rect::from(w.little_at.at.x); let s = if hot && m < 0.01 { s.zoom(1.05) } else { s }; r = r.mix(&s.shift(off + away, 0.0), e); fluid |= w.little_at.k.moving || self.aside.tuck.moving || w.little_at.at.moving; if w.little_at.hidden || full { a *= (1.0 - e.min(1.0)).max(m); if a < 0.004 { return; } } } if let (Some(s), true) = (slot, m > 0.0005) { r = r.mix(&s.shift(off * (1.0 - m), 0.0), m); fluid = true; }
        if d > 0.0005 && self.conf.dock_way != "zoom" && slot.is_none() && m < 0.0005 { let keep = c.fluid; c.fluid = true; c.with(|c| { c.fade(a); flow(c, w, r, dock, (d * 1.03).clamp(0.0, 1.0), theme); }); c.fluid = keep; return; }
        if d > 0.0005 { let e = d.clamp(0.0, 1.0); r = r.mix(&dock, d); a *= 1.0 - e * e * e; fluid = true; } if a < 0.004 || r.w < 1.0 { return; }
        let k = r.w / w.now().w.max(1.0); let rad = w.radius() * k.min(1.0); let src = w.src(); let f = w.focus.val().clamp(0.0, 1.0); let keep = c.fluid; c.fluid = fluid; let top = w.top() * k; let (px, _) = w.size_px();
        c.with(|c| {
            c.fade(a); if w.fit != Fit::Full { let s = 0.6 + 0.4 * f + 0.25 * l; c.shadow(r, rad, 30.0 * k * s, 16.0 * k * s, black(if theme.dark { 0.46 } else { 0.30 } * (0.55 + 0.45 * f)), true); c.shadow(r, rad, 2.5, 0.5, black(0.35), true); }
            let ks = k / c.scale; for g in &w.behind { let b = rect(r.x + g.r.x * ks, r.y + g.r.y * ks, g.r.w * ks, g.r.h * ks); let look = gfx::Look { blur: g.look.blur * ks, ..g.look }; let hit = |x: bool, y: bool, z: f32| if x && y { rad.max(z * ks) } else { z * ks }; let (l0, t0, r0, b0) = (g.r.x < 1.0, g.r.y < 1.0, g.r.right() > px - 1.0, g.r.bottom() > w.at.x[3] * c.scale - 1.5);
                // (a side that lies straight against what the app draws goes a little below it: no line of what is behind shows between the two)
                let z = g.rad; let e = |x: bool, a: usize, d: usize| if !x && z[a] == 0.0 && z[d] == 0.0 { 1.5 * ks } else { 0.0 }; let (el, et, er, eb) = (e(l0, 0, 3), e(t0, 0, 1), e(r0, 1, 2), e(b0, 2, 3)); let b = rect(b.x - el, b.y - et, b.w + el + er, b.h + et + eb);
                c.glass(b, [hit(l0, t0, g.rad[0]), hit(r0, t0, g.rad[1]), hit(r0, b0, g.rad[2]), hit(l0, b0, g.rad[3])], look); }
            if top > 0.0 { let b = rect(r.x, r.y, r.w, top); let l = gfx::Look { blur: 0.0, sat: 1.0, gain: 1.0, tint: theme.tone(ui::Tone::Window) }; c.glass(b, [rad, rad, 0.0, 0.0], l); let _l = gfx::Letters::round(false); let t = gfx::text(&w.title, &gfx::Style::new(13.0, 600), &gfx::Lay { width: (r.w - 180.0).max(10.0), align: gfx::Align::Center, lines: 1 }); c.text(&t, r.x + 90.0, r.y + top / 2.0 - t.h / 2.0, theme.tone(ui::Tone::Text).fade(0.55 + 0.45 * f)); }
            let b = rect(r.x, r.y + top, r.w, r.h - top); let rr = if top > 0.0 { [0.0, 0.0, rad, rad] } else { [rad; 4] }; if let Some(img) = &img { c.image4(img, Some(src), b, rr, None); }
            if let Some(v) = &w.way { let whole = b; let mut b = b; let (mut kx, mut ky) = (b.w / v.size.0.max(1.0), b.h / v.size.1.max(1.0)); if let (false, Some((s, x, y))) = (w.at.moving, w.seat()) { c.fill(whole, 0.0, hex(0)); (kx, ky) = (k * s, k * s); b = rect(b.x + x * k, b.y + y * k, v.size.0 * kx, v.size.1 * ky); } else if !w.at.moving && ((kx - k).abs() * v.size.0 > 0.6 || (ky - k).abs() * v.size.1 > 0.6) { (kx, ky) = (k, k); if v.size.0 < w.r.w - 1.0 || v.size.1 < w.r.h - w.top() - 1.0 { c.image4(&blank(theme), None, b, rr, None); } }
                let put = |c: &mut Rec, l: &crate::win::Layer| c.image(&l.img, Some(l.src), rect(b.x + l.dst.x * kx, b.y + l.dst.y * ky, l.dst.w * kx, l.dst.h * ky), 0.0, None);
                // (glass has the corners of the window where it reaches them)
                for (q, z) in &v.mist { let (l0, t0, r0, b0) = (q.x < 1.0, q.y < 1.0, q.right() > v.size.0 - 1.0, q.bottom() > v.size.1 - 1.0); let e = |x: bool, y: bool, n: usize| if x && y { rr[n] } else { z * kx }; c.glass(rect(b.x + q.x * kx, b.y + q.y * ky, q.w * kx, q.h * ky), [e(l0, t0, 0), e(r0, t0, 1), e(r0, b0, 2), e(l0, b0, 3)], mist(&theme, k)); }
                c.with(|c| { c.clip_round(b, rr); for l in &v.layers { put(c, l); }
                    // (what the program has where our buttons are: its bar goes on over it, as it is just beside them)
                    let h = w.hides(); if h > 0.0 { let (y, tall) = (0.0, 2.0 * w.line()); if let Some(l) = v.layers.iter().rev().find(|l| l.dst.x <= 0.5 && l.dst.y <= 0.5 && l.dst.right() > h + 2.0 && l.dst.bottom() > tall) { let (fx, fy) = (l.src.w / l.dst.w, l.src.h / l.dst.h); c.image(&l.img, Some(rect(l.src.x + (h - l.dst.x) * fx, l.src.y + (y - l.dst.y) * fy, fx.min(1.0), tall * fy)), rect(b.x, b.y + y * ky, h * kx, tall * ky), 0.0, None); } } }); }
            if w.fit != Fit::Full { let h = theme.hair(); c.ring(r.inset(-1.0), rad + 1.0, 1.0, h.fade(0.7)); let rim = if theme.dark { gfx::Paint::Linear((0.0, 0.0), (0.0, 1.0), vec![(0.0, white(0.27)), (0.2, white(0.12)), (1.0, white(0.09))]) } else { gfx::Paint::down(white(0.9), white(0.35)) }; c.ring(r, rad, 1.0, rim); }
            if w.lit() && m < 0.3 {
                let v = w.veil.val(); if v > 0.01 && top == 0.0 { let b = rect(r.x + 10.0 * k, r.y + 12.0 * k, 73.0 * k, 28.0 * k).zoom(0.86 + 0.14 * v); let l = theme.look(ui::Glass::Inner); c.with(|c| { c.fade(v.clamp(0.0, 1.0)); c.glass(b, [14.0 * k; 4], gfx::Look { blur: 11.0, tint: l.tint.with_a(0.44), ..l }); c.shadow(b, 14.0 * k, 9.0 * k, 3.0 * k, black(if theme.dark { 0.34 } else { 0.14 }), true); c.ring(b, 14.0 * k, 1.0, theme.rim()); }); }
                let hot = w.lights.val().clamp(0.0, 1.0); for (j, (col, dark)) in LIGHTS.iter().enumerate() { let b = rect(r.x + (19.0 + 21.0 * j as f32) * k, r.y + (w.line() - 6.5) * k, 13.0 * k, 13.0 * k); let b = if w.hold.0 == j as u8 && (w.hold.1.moving || w.hold.1.val() != 0.0 || !w.hold.2.still()) { let b = b.zoom(1.0 - 0.18 * w.hold.1.val()); let q = w.hold.2.shape(b.w, b.h); rect(b.x + q[0], b.y + q[1], q[2], q[3]) } else { b }; let off = theme.tone(ui::Tone::Press); let on = f.max(hot); c.fill(b, 6.5 * k, off.mix(hex(*col), on)); c.ring(b, 6.5 * k, 1.0, black(0.10)); if on > 0.02 { light_sign(c, j, b, hex(*dark).fade(on)); } } }
        });
        c.fluid = keep; let _ = front;
    }
    /// The app that this file is, or that a link leads to.
    pub fn app_behind(&self, f: &str) -> Option<&crate::apps::App> { let p = std::path::Path::new(f); let q = std::fs::canonicalize(p).unwrap_or(p.into()); self.apps.all.iter().find(|a| !a.path.as_os_str().is_empty() && (a.path == p || a.path == q || std::fs::canonicalize(&a.path).is_ok_and(|x| x == q))) }
    pub fn file_icon(&self, f: &str) -> String { let e = f.rsplit('.').next().unwrap_or("").to_lowercase(); match e.as_str() { "apkg" => apkg::picture(std::path::Path::new(f)).unwrap_or("app".into()), "exe" | "msi" | "deb" | "appimage" | "flatpak" => "installer".into(), "desktop" => self.app_behind(f).map_or("app".into(), |a| a.icon.clone()), _ => crate::desk::picture(self, f, f.rsplit('/').next().unwrap_or(f), std::path::Path::new(f).is_dir(), 0).0 } }
}
/// A window that flows into its icon, like a spirit into its lamp: it is drawn in
/// thin stripes; first its foot finds the icon, then the rest follows.
fn flow(c: &mut Rec, w: &Win, r: Rect, dock: Rect, d: f32, theme: Theme) {
    let px = 1.0 / c.scale; let ease = |t: f32| { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }; let (wide, end) = (ease(d / 0.55), dock.cy()); let (y0, y1) = (r.y + (end - r.y) * ease((d - 0.22) / 0.78), r.bottom() + (end - r.bottom()) * ease(d / 0.72)); if end - r.y < 40.0 { return; } let (dx0, dx1) = (dock.cx() - dock.w * 0.40, dock.cx() + dock.w * 0.40);
    let sides = |y: f32| { let s = ease((y - r.y) / (end - r.y)) * wide; (r.x + (dx0 - r.x) * s, r.right() + (dx1 - r.right()) * s) }; let k = r.w / w.now().w.max(1.0); let rad = w.radius() * k.min(1.0); let top = w.top();
    if d < 0.3 { let q = 1.0 - d / 0.3; c.shadow(r, rad, 30.0, 16.0, black(0.42 * q * q), true); } c.fade(1.0 - ease((d - 0.90) / 0.10));
    // what lies in the window, in its own measure from 0 to 1
    let (ww, wh) = (w.now().w.max(1.0), w.now().h.max(1.0)); let mut parts: Vec<(Arc<Image>, Rect, Rect)> = vec![]; let ground = theme.tone(ui::Tone::Window);
    if let Some(i) = &w.img { let s = w.src(); parts.push((i.clone(), s, rect(0.0, 0.0, 1.0, 1.0))); } if let Some(v) = &w.way { let h = (wh - top).max(1.0); let (kx, ky) = (1.0 / v.size.0.max(1.0), h / wh / v.size.1.max(1.0)); for l in &v.layers { parts.push((l.img.clone(), l.src, rect(l.dst.x * kx, top / wh + l.dst.y * ky, l.dst.w * kx, l.dst.h * ky))); } }
    // (every stripe is whole lines of the screen: nothing shines through between them)
    let (l0, l1) = ((y0 * c.scale).round() as i32, (y1 * c.scale).round().max((y0 * c.scale).round() + 1.0) as i32); let tall = (l1 - l0) as f32; let thick = ((l1 - l0) / 420 + 1).max(2); let mut j = l0; while j < l1 {
        let e = (j + thick).min(l1); let (a, b) = ((j - l0) as f32 / tall, (e - l0) as f32 / tall); let (ya, yb) = (j as f32 * px, e as f32 * px); j = e; let (l, q) = sides((ya + yb) / 2.0);
        // (the round corners, stripe by stripe)
        let v = (a + b) / 2.0 * wh; let v = v.min(wh - v); let cut = if v < rad { (rad - (rad * rad - (rad - v) * (rad - v)).max(0.0).sqrt()) / ww } else { 0.0 }; let x = |u: f32| l + (q - l) * u; let at = |u0: f32, u1: f32| rect(x(u0), ya, x(u1) - x(u0), yb - ya);
        c.fill(at(cut, 1.0 - cut), 0.0, ground); for (i, s, p) in &parts { let (u0, u1, v0, v1) = (p.x.max(cut), p.right().min(1.0 - cut), p.y.max(a), p.bottom().min(b)); if u1 <= u0 || v1 <= v0 { continue; } let (fx, fy) = (s.w / p.w, s.h / p.h); let ys = l0 as f32 * px; let h = tall * px; let o = rect(x(u0), ys + h * v0, x(u1) - x(u0), h * (v1 - v0)); c.image(i, Some(rect(s.x + (u0 - p.x) * fx, s.y + (v0 - p.y) * fy, (u1 - u0) * fx, (v1 - v0) * fy)), o, 0.0, None); }
        let e = px; let rim = white(if theme.dark { 0.16 } else { 0.5 }); let o = at(cut, 1.0 - cut); c.fill(rect(o.x, o.y, e, yb - ya), 0.0, rim); c.fill(rect(o.right() - e, o.y, e, yb - ya), 0.0, rim);
    }
    if w.lit() { for (j, (col, _)) in LIGHTS.iter().enumerate() { let v = w.line() / wh; let y = y0 + (y1 - y0) * v; let (l, q) = sides(y); let (sx, sy) = ((q - l) / ww, (y1 - y0) / wh); let b = rect(l + (19.0 + 21.0 * j as f32) * sx, y - 6.5 * sy, 13.0 * sx, 13.0 * sy); c.fill(b, b.w.min(b.h) / 2.0, hex(*col)); } }
}
/// What is seen where a program has not drawn yet.
fn blank(t: Theme) -> Arc<Image> { static B: std::sync::OnceLock<[Arc<Image>; 2]> = std::sync::OnceLock::new(); B.get_or_init(|| [Image::from(1, 1, vec![0xfff4f4f6]), Image::from(1, 1, vec![0xff1c1c1f])])[t.dark as usize].clone() }
/// Small and out of focus.
/// What a program that draws itself gets behind it when it asks for it: the blur of our own windows, and no colour, since it brings its own.
fn mist(t: &Theme, k: f32) -> gfx::Look { gfx::Look { blur: 34.0 * k, sat: 1.7, gain: 1.0, tint: if t.solid { t.tone(ui::Tone::Window).with_a(0.96) } else { hex(0).with_a(0.0) } } }
fn soft(i: &Arc<Image>) -> Arc<Image> { let (w, h) = ((i.w / 5).max(8), (i.h / 5).max(8)); let s = i.cover(w, h); let o = Image::new(w, h); let mut c = Rec::new(w, h, 1.0); let f = rect(0.0, 0.0, w as f32, h as f32); c.image(&s, None, f, 0.0, None); c.glass(f, [0.0; 4], gfx::Look { blur: w as f32 / 26.0, sat: 1.35, gain: 1.0, tint: gfx::Color([0.0; 4]) }); Renderer::default().draw(&c.list, &o, &[], false); Image::from(w, h, o.px().to_vec()) }
/// The three buttons of a window (close, put away, fill the screen), and a darker tone of each for its sign.
pub const LIGHTS: [(u32, u32); 3] = [(0xe0635c, 0x7d1f1a), (0xd8a53f, 0x74500a), (0x5aae68, 0x1c5a29)];
/// A cross, a line, a square: drawn, so that they are as sharp as the button is round.
fn light_sign(c: &mut Rec, j: usize, b: Rect, k: Color) {
    let (x, y) = (b.cx(), b.cy()); let u = b.w.min(b.h) / 13.0; let r = 2.55 * u; let w = 1.45 * u; match j {
        0 => { let mut p = gfx::Path::new(); p.go(x - r, y - r); p.line(x + r, y + r); p.go(x + r, y - r); p.line(x - r, y + r); c.path(&p.stroke(w, 1.0), &gfx::Xf::ONE, k); }
        1 => c.fill(rect(x - 3.1 * u, y - w / 2.0, 6.2 * u, w), w / 2.0, k),
        _ => c.ring(rect(x - 2.9 * u, y - 2.9 * u, 5.8 * u, 5.8 * u), 1.3 * u, 1.3 * u, k),
    }
}
pub fn lights_at(x: f32, y: f32) -> Option<u8> { if !(12.0..40.0).contains(&y) { return None; } (0..3).find(|i| { let c = 25.5 + 21.0 * *i as f32; (x - c).abs() < 10.5 }) }
/// The pointer over an edge (1 left, 2 right, 4 top, 8 bottom) or a corner.
fn along(e: u8) -> ui::Cursor { use ui::Cursor::*; match e { 5 | 10 => Falling, 6 | 9 => Rising, e if e & 3 != 0 => EastWest, _ => NorthSouth } }
pub fn edge_of(w: &Win, x: f32, y: f32) -> u8 { if w.spec.fixed || w.fit == Fit::Full { return 0; } let r = w.now(); let (o, i, c) = (6.0, 3.0, 16.0); if !r.inset(-o).has(x, y) { return 0; } let near = |d: f32, m: f32| d < m; let (l, rr, t, b) = (x - r.x, r.right() - x, y - r.y, r.bottom() - y); if !(near(l, i) || near(rr, i) || near(t, i) || near(b, i)) { return 0; } (near(l, if near(t, i) || near(b, i) { c } else { i }) as u8) | (near(rr, if near(t, i) || near(b, i) { c } else { i }) as u8) << 1 | (near(t, if near(l, i) || near(rr, i) { c } else { i }) as u8) << 2 | (near(b, if near(l, i) || near(rr, i) { c } else { i }) as u8) << 3 }
pub fn theme_of(c: &Conf, t: &lang::Time) -> Theme { let night = t.h < 7 || t.h >= 19; Theme { dark: match c.shade { Shade::Dark => true, Shade::Light => false, Shade::Auto => night }, accent: Color::parse(&c.accent).unwrap_or(hex(0xff0084)), solid: c.solid, quiet: false, flat: c.glass == "blur", letters: gfx::clock_face(&c.letters) } }

/// What was copied, for a place where one writes: the picture of another program is no words.
fn words(clip: &str) -> String { if crate::goods::kept(clip) { String::new() } else { clip.into() } }
#[cfg(test)]
mod keys_tests {
    use crate::{board::{Board, In, Owner, WayOut}, conf::Conf};
    fn go(b: &mut Board, s: f32) { for _ in 0..(s * 60.0) as usize { b.tick(1.0 / 60.0); } }
    /// The key with the sign of the system, held, and another one.
    fn with(b: &mut Board, k: &str) { let s = ui::Key { cmd: true, ..ui::Key::plain("super") }; let k = ui::Key { cmd: true, ..ui::Key::plain(k) }; for (k, d) in [(&s, true), (&k, true), (&k, false), (&s, false)] { b.input(In::Key(k.clone(), d)); } go(b, 0.7); }
    #[test] fn a_program_that_draws_itself_is_closed_like_the_others() {
        let mut b = Board::new(1440, 900, 1.0, Conf { done: true, ..Default::default() }, true); b.setup = None; go(&mut b, 0.5);
        let w = b.new_win(Owner::Way(7), "app", wire::Spec { w: 600.0, h: 400.0, ..Default::default() }); b.win(w).unwrap().appear(); b.raise(w); b.refocus(); go(&mut b, 0.7); let closes = |b: &mut Board| std::mem::take(&mut b.ways).iter().filter(|o| matches!(o, WayOut::Close(7))).count(); closes(&mut b);
        with(&mut b, "w"); assert_eq!(closes(&mut b), 1); with(&mut b, "q"); assert_eq!(closes(&mut b), 1); with(&mut b, "e"); assert_eq!(closes(&mut b), 0, "the rest is not ours"); with(&mut b, "m"); assert!(!b.wins.iter().any(|x| x.id == w && x.seen()), "put away");
    }
}
