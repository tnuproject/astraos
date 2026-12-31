//! What the right button brings: on windows, in the Dock, in the bar and on the desktop.
use crate::bar::B;
use crate::board::*;
use crate::lang::{t, tf};
use crate::pane::Acts;
use crate::win::{Fit, Owner};
use gfx::{rect, Rect};
use ui::{item, line, Item};

/// The commands of a program as they are in the bar, to be chosen elsewhere.
fn carry(v: &[Item], c: u32, a: &mut Acts) -> Vec<Item> { v.iter().map(|i| { let mut i = i.clone(); i.act = if i.act != 0 { a.on(Msg::Command(c, i.act)) } else { 0 }; i.kids = carry(&i.kids, c, a); i }).collect() }
fn conf(k: &str, v: impl Into<serde_json::Value>) -> Msg { Msg::Conf(k.into(), v.into()) }

impl Board {
    /// What can be done with a window itself.
    pub fn win_items(&self, id: u32, a: &mut Acts) -> Vec<Item> {
        let w = self.wins.iter().find(|w| w.id == id); let (fixed, fit) = w.map_or((true, Fit::Free), |w| (w.spec.fixed, w.fit)); let mut to = |s: &str, f: Fit, i: &str| item(&t(s), a.on(Msg::Fit(id, f))).sym(i);
        let places = vec![to("Left Half", Fit::Left, "square-half"), to("Right Half", Fit::Right, "square-half"), to("Top Half", Fit::Top, "square-half-bottom"), to("Bottom Half", Fit::Bottom, "square-half-bottom"), line(), to("Top Left", Fit::TopLeft, "arrow-up-left"), to("Top Right", Fit::TopRight, "arrow-up-right"), to("Bottom Left", Fit::BottomLeft, "arrow-down-left"), to("Bottom Right", Fit::BottomRight, "arrow-down-right")];
        vec![item(&t("Minimize"), a.on(Msg::Win(id, W::Min))).sym("minus").keys("cmd+m"), item(&t(if fit == Fit::Free { "Zoom" } else { "Restore" }), a.on(Msg::Win(id, W::Zoom))).sym("frame-corners").off(fixed), item(&t(if fit == Fit::Full { "Leave Full Screen" } else { "Full Screen" }), a.on(Msg::Win(id, W::Full))).sym("arrows-out-simple").keys("f11").off(fixed),
            item(&t("Keep in Front"), a.on(Msg::Win(id, W::Above))).sym("push-pin").on(w.is_some_and(|w| w.above)).off(w.is_none()), line(), item(&t("Move & Resize"), 0).sym("squares-four").off(fixed).sub(places)]
    }
    /// The right button somewhere in a window where nothing has a menu of its own: what the program can do, and what can be done with the window.
    pub fn win_menu(&mut self, id: u32) {
        let mut a = Acts::default(); let Some(w) = self.wins.iter().find(|w| w.id == id) else { return }; let (app, owner) = (w.app.clone(), w.owner); let mut v = vec![];
        // (few commands stand there at once, many are under the names of their menus)
        if let Owner::Client(c, _) = owner { let ms: Vec<_> = self.clients.menus(c).iter().filter(|m| !m.items.is_empty()).cloned().collect(); let flat = ms.iter().map(|m| m.items.len()).sum::<usize>() < 11;
            for m in ms { let l = carry(&m.items, c, &mut a); if flat { if !v.is_empty() { v.push(line()); } v.extend(l); } else { v.push(item(&m.title, 0).sub(l)); } } if !v.is_empty() { v.push(line()); } }
        let own = self.win_items(id, &mut a); if v.is_empty() { v.extend(own); v.push(line()); } else { v.push(item(&t("Window"), 0).sym("app-window").sub(own)); } v.push(item(&t("Close Window"), a.on(Msg::Win(id, W::Close))).sym("x").keys("cmd+w"));
        if !matches!(owner, Owner::Own(_)) { let n = self.apps.name(&app); v.push(item(&tf("Quit {}", &n), a.on(Msg::Quit(app))).sym("x-circle").keys("cmd+q")); } let [x, y] = self.mouse; self.shell_menu(v, a, rect(x, y, 0.0, 0.0), true);
    }
    /// Programs that are not ours: another window, and whatever else their entry says they can be started for.
    pub fn again_items(&self, id: &str, run: bool, a: &mut Acts) -> Vec<Item> {
        let Some(x) = self.apps.get(id).filter(|x| !x.exec.is_empty() && (!x.system || id == "browser")) else { return vec![] }; let mut v = vec![]; let new = x.acts.iter().any(|(n, e)| e.contains("new-window") || *n == t("New Window"));
        if run && !new { v.push(item(&t("New Window"), a.on(Msg::Again(id.into(), None))).sym("plus")); } for (i, (n, _)) in x.acts.iter().enumerate() { v.push(item(n, a.on(Msg::Again(id.into(), Some(i)))).sym("plus")); } v
    }
    /// The menu of a program in the Dock.
    pub fn dock_items(&self, id: &str, run: bool, a: &mut Acts) -> Vec<Item> {
        let mut v = vec![]; let run = run || self.clients.strangers().iter().any(|s| s == id); let top = self.active().map(|w| w.id); let wins: Vec<(u32, String, bool)> = self.wins.iter().filter(|w| w.app == id && w.ready && !w.dying).map(|w| (w.id, w.title.clone(), w.min)).collect();
        for (n, s, min) in &wins { let s = s.trim_end_matches("Mozilla Firefox").trim_end_matches("Planet").trim_end_matches([' ', '-', '—']); let s = if s.is_empty() { self.apps.name(id) } else { s.to_string() }; v.push(item(&s, a.on(Msg::Win(*n, W::Front))).sym(if *min { "minus-square" } else { "app-window" }).on(Some(*n) == top)); } if !wins.is_empty() { v.push(line()); }
        if !run { v.push(item(&t("Open"), a.on(Msg::Open(id.into()))).sym("arrow-square-out")); }
        // (what the program itself offers for a new one: a window, a tab, a note, a message)
        if let Some(c) = self.clients.by_app(id) { let new: Vec<Item> = self.clients.menus(c).iter().flat_map(|m| m.items.iter()).filter(|m| !m.off && m.act != 0 && matches!(m.keys.as_str(), "cmd+n" | "cmd+t" | "cmd+shift+n")).cloned().collect(); let any = !new.is_empty(); for m in carry(&new, c, a) { v.push(m); } if any { v.push(line()); } }
        else { let more = self.again_items(id, run, a); let any = !more.is_empty(); v.extend(more); if any { v.push(line()); } }
        let pin = self.conf.dock.iter().any(|d| d == id); let login = self.conf.login.iter().any(|d| d == id); let path = self.apps.get(id).map(|x| x.path.clone()).filter(|p| !p.as_os_str().is_empty()); let known = self.apps.get(id).is_some_and(|_| !self.apps.guests.iter().any(|g| g.id == id));
        let mut o = vec![item(&t("Keep in Dock"), a.on(Msg::Pin(id.into(), !pin))).sym("push-pin").on(pin)]; if known { let mut l = self.conf.login.clone(); if login { l.retain(|x| x != id); } else { l.push(id.into()); } o.push(item(&t("Open at Login"), a.on(conf("login", l))).sym("sign-in").on(login)); } if let Some(p) = path.as_ref().and_then(|p| p.parent()) { o.push(item(&t("Show in Files"), a.on(Msg::OpenFile(p.display().to_string()))).sym("folder-open")); o.push(item(&t("Add to Desktop"), a.on(conf("desk_app", id))).sym("desktop")); }
        v.push(item(&t("Options"), 0).sym("dots-three-circle").sub(o)); if !run { return v; }
        v.push(line()); if wins.len() > 1 { v.push(item(&t("Show All Windows"), a.on(conf("show_app", id))).sym("squares-four")); }
        if wins.iter().any(|w| !w.2) { v.push(item(&t("Hide"), a.on(Msg::Hide(id.into()))).sym("eye-slash")); } else if !wins.is_empty() { v.push(item(&t("Show"), a.on(Msg::Open(id.into()))).sym("eye")); }
        v.push(item(&t("Quit"), a.on(Msg::Quit(id.into()))).sym("x-circle")); v.push(item(&t("Force Quit"), a.on(Msg::Kill(id.into()))).sym("warning-octagon").red()); v
    }
    pub fn dock_look(&self, a: &mut Acts) -> Vec<Item> { let z = self.conf.dock_zoom > 0.0; let hd = self.conf.dock_hide; let on = self.conf.dock_side.clone(); let at: Vec<Item> = [("bottom", "Bottom"), ("left", "Left"), ("right", "Right")].iter().map(|(k, n)| item(&t(n), a.on(conf("dock_side", *k))).on(on == *k)).collect(); vec![item(&t("Position"), 0).sub(at), item(&t("Magnification"), a.on(conf("dock_zoom", if z { 0.0 } else { 0.55 }))).on(z), item(&t("Hide automatically"), a.on(conf("dock_hide", !hd))).on(hd), line(), item(&t("Dock Settings…"), a.on(Msg::Settings("dock".into()))).sym("gear-six")] }
    /// The moon in the bar: how long it stays quiet.
    pub fn quiet_items(&self, a: &mut Acts) -> Vec<Item> { let f = self.conf.focus; vec![item(&t("Do not disturb"), a.on(Msg::Focus(!f))).on(f), line(), item(&t("For 1 hour"), a.on(conf("quiet_for", 60))), item(&t("For 3 hours"), a.on(conf("quiet_for", 180))), item(&t("Until tomorrow"), a.on(conf("quiet_for", 0))), line(), item(&t("Settings…"), a.on(Msg::Settings("notifications".into()))).sym("gear-six")] }
    /// The right button in the bar. false: it does there what the left one does.
    pub fn bar_menu(&mut self, i: Option<usize>, x: f32) -> bool {
        let mut a = Acts::default(); let k = i.and_then(|i| self.bar.items.get(i)).cloned(); let r: Rect = k.as_ref().map_or(rect(x, 0.0, 0.0, crate::bar::H - 2.0), |k| rect(k.1.x, 0.0, k.1.w, crate::bar::H - 2.0)); let set = |a: &mut Acts, s: &str, p: &str| item(&t(s), a.on(Msg::Settings(p.into()))).sym("gear-six"); let s = &self.host.sys;
        let v = match k.map(|k| k.0) {
            None => vec![item(&t("Show All Windows"), a.on(Msg::Panel(P::Mission))).sym("squares-four"), item(&t("Activity"), a.on(Msg::Open("activity".into()))).sym("pulse"), line(), set(&mut a, "Settings…", "general")],
            Some(B::Wifi(_)) => { let on = s.wifi; vec![item(&t("Wi-Fi"), a.on(Msg::Wifi(!on))).on(on), line(), set(&mut a, "Wi-Fi Settings…", "wifi")] }
            Some(B::Clock(_)) => { let (h, f) = (self.conf.h24, self.conf.focus); vec![item(&t("24 hours"), a.on(conf("h24", !h))).on(h), item(&t("Do not disturb"), a.on(Msg::Focus(!f))).on(f), line(), item(&t("Calendar"), a.on(Msg::Open("calendar".into()))).sym("calendar-blank"), set(&mut a, "Date & Time…", "general")] }
            Some(B::Control) => { let (m, n, d) = (s.mute, self.conf.night, self.theme.dark); vec![item(&t("Mute"), a.on(Msg::Mute)).on(m), item(&t("Night Light"), a.on(Msg::Night(!n))).on(n), item(&t("Dark"), a.on(Msg::Dark(!d))).on(d), line(), set(&mut a, "Sound…", "sound"), set(&mut a, "Display…", "display"), set(&mut a, "Bluetooth…", "bluetooth")] }
            Some(B::Miria) => vec![item(&t("Open"), a.on(Msg::Panel(P::Miria))).sym("sparkle"), set(&mut a, "Miria Settings…", "miria")],
            Some(B::Petal(..)) => { let p = self.conf.petal.clone(); let mut who = |s: &str, k: &str| item(&t(s), a.on(conf("petal", k))).on(p == k); let mut v = vec![who("Always", "always"), who("While PetalDrop is open", "open"), who("Never", "never")]; v.insert(0, item(&t("Who can see this computer"), 0).off(true)); v.push(line()); v.push(item(&t("Open"), a.on(Msg::Panel(P::Petal))).sym("flower-lotus")); v }
            Some(B::Live(..)) => vec![item(&t("Play or pause"), a.on(Msg::Media("play"))).sym("play-pause"), item(&t("Next"), a.on(Msg::Media("next"))).sym("skip-forward"), item(&t("Previous"), a.on(Msg::Media("prev"))).sym("skip-back")],
            _ => return false,
        }; self.alone(); self.shell_menu(v, a, r, false); self.bar.open = i; true
    }
    pub fn desk_menu(&mut self) {
        let mut a = Acts::default(); let [x, y] = self.mouse; let bare = !self.wins.iter().any(|w| w.seen() && w.space == self.space);
        let mut v = vec![item(&t("New Folder"), a.on(conf("new_folder", 0))).sym("folder-plus"), item(&t("Open Desktop Folder"), a.on(Msg::OpenFile(crate::desk::folder().display().to_string()))).sym("folder-open"), item(&t("Open Terminal"), a.on(Msg::Open("terminal".into()))).sym("terminal-window"), line()];
        v.extend(self.desk_ways(&mut a)); v.extend(vec![line(),
            item(&t("Show All Windows"), a.on(Msg::Panel(P::Mission))).sym("squares-four").off(bare), item(&t("Take a Screenshot"), a.on(Msg::Shot(crate::shot::C::Tools))).sym("camera"), line(),
            item(&t("Change Wallpaper…"), a.on(Msg::Settings("wallpaper".into()))).sym("image"), item(&t("Edit Widgets…"), a.on(Msg::Settings("widgets".into()))).sym("squares-four"), item(&t("Display…"), a.on(Msg::Settings("display".into()))).sym("monitor"), line(), item(&t("Settings"), a.on(Msg::Open("settings".into()))).sym("gear-six")]);
        self.shell_menu(v, a, rect(x, y, 0.0, 0.0), true);
    }
    /// End a program that does not answer any more. What it had not saved is lost.
    pub fn kill(&mut self, app: &str) {
        self.clients.kill(app); let v: Vec<(u32, Owner)> = self.wins.iter().filter(|w| w.app == app && !w.dying).map(|w| (w.id, w.owner)).collect(); for (id, o) in v { match o { Owner::Way(n) => self.ways.push(WayOut::Kill(n)), _ => self.close_win(id) } } self.stale = true;
    }
    /// What the person wants to find open after signing in.
    pub fn at_login(&mut self) { for id in self.conf.login.clone() { if let Some(a) = self.apps.get(&id).cloned() { if self.clients.by_app(&id).is_none() { self.clients.launch(&a, &[], &self.conf); } } } }
}
