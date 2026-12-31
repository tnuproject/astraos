//! What programs may ask the system for. Those of the system may ask for
//! more; what only an administrator may is done by `astrad`.
use crate::board::*;
use crate::control::Dialog;
use crate::lang::{t, tf};
use serde_json::{json, Value};
use wire::ToApp;

const OPEN: [&str; 17] = ["pick", "sign", "sound", "sys", "conf", "apps", "weather", "notes", "confirm", "url", "look", "clip", "langs", "live", "keys", "open", "miria"];
fn b(v: &Value) -> bool { v.as_bool().unwrap_or(false) }
fn s(v: &Value) -> String { v.as_str().unwrap_or("").to_string() }
fn n(v: &Value) -> f32 { v.as_f64().unwrap_or(0.0) as f32 }

impl Board {
    pub fn ask(&mut self, c: u32, id: u32, what: &str, with: Value) {
        // (by what runs at the other end, also when it has no window yet)
        let ours = self.host.demo || self.apps.all.iter().any(|a| a.system && self.clients.is(c, &a.path));
        if !ours && !OPEN.contains(&what) { self.clients.send(c, &ToApp::Answer { id, ok: false, with: "not allowed".into() }); return; } let r = self.do_ask(c, id, what, with); if let Some(r) = r { let (ok, with) = match r { Ok(v) => (true, v), Err(e) => (false, e.into()) }; self.clients.send(c, &ToApp::Answer { id, ok, with }); } self.stale = true;
    }
    fn do_ask(&mut self, c: u32, id: u32, what: &str, w: Value) -> Option<Result<Value, String>> {
        let yes = Some(Ok(json!(true)));
        match what {
            "pick" => { self.pick_start(crate::pick::For::App(c, id)); None }
            "drawn" => Some(Ok(json!(if gfx::gl::on() { "card" } else { "processor" }))), "sys" => Some(Ok(json!(self.host.sys))), "conf" => { let k = s(&w); Some(Ok(if k.is_empty() { json!(self.conf) } else { self.conf.get(&k) })) } "set" => { let k = s(&w["k"]); if self.conf.set(&k, w["v"].clone()) { self.apply(&k); yes } else { Some(Err("no such setting".into())) } }
            "apps" => Some(Ok(self.apps.all.iter().map(|a| json!({ "id": a.id, "name": a.name, "icon": a.icon, "system": a.system, "cat": a.cat, "path": a.path, "ours": a.exec.is_empty() || a.system, "hidden": a.hidden, "version": a.version, "opens": a.opens })).collect())), "weather" => { let k = crate::sky::now(); Some(Ok(json!({ "city": k.city, "temp": k.temp, "feels": k.feels, "code": k.code, "word": crate::sky::word(k.code), "symbol": crate::sky::symbol(k.code, k.day), "day": k.day, "hi": k.hi, "lo": k.lo, "wet": k.wet, "wind": k.wind, "known": k.known, "hours": k.hours.iter().map(|h| json!({ "h": h.0, "temp": h.1, "symbol": crate::sky::symbol(h.2, h.3) })).collect::<Vec<_>>(), "days": k.days.iter().map(|d| json!({ "day": crate::lang::cap(crate::lang::day(d.0)), "symbol": crate::sky::symbol(d.1, true), "lo": d.2, "hi": d.3 })).collect::<Vec<_>>() }))) }
            "net" => { let tx = self.host.tx.clone(); let demo = self.host.demo; let p = self.host.clone_poke(); self.host.job(move || { let r = match s(&w["do"]).as_str() { "set" if !demo => crate::nets::set(&w), "again" if !demo => crate::nets::again(&s(&w["id"])), "hidden" if !demo => crate::nets::hidden(&s(&w["name"]), &s(&w["pass"])), "look" => Ok(if demo { crate::nets::demo() } else { crate::nets::look() }), _ => Ok(json!(true)) }; let _ = p.send(()); let _ = tx.send((c as u64, id, r)); crate::wake(); }); None }
            "screens" => Some(Ok(self.screens_say())),
            "cameras" => { let tx = self.host.tx.clone(); self.host.job(move || { let _ = tx.send((c as u64, id, Ok(crate::cameras::all()))); crate::wake(); }); None } "cursors" => Some(Ok(crate::cursor::all(&self.conf))), "cursor_add" => Some(crate::cursor::add(&s(&w))), "cursor_drop" => { crate::cursor::drop(&s(&w)); if self.conf.cursor == s(&w) { self.conf.set("cursor", "".into()); self.apply("cursor"); } yes }
            "wallpapers" => { let mut v: Vec<String> = std::fs::read_dir(gfx::assets::dir().join("wallpapers")).into_iter().flatten().flatten().filter_map(|e| { let n = e.file_name(); let n = n.to_string_lossy(); n.strip_suffix("_dark.png").or(n.strip_suffix(".art")).filter(|n| !n.starts_with('.')).map(Into::into) }).collect(); v.sort_by_key(|n| (n != "wallpaper", n.clone())); Some(Ok(json!(v))) }
            "langs" => Some(Ok(crate::lang::LANGS.iter().map(|l| json!({ "id": l.0, "name": l.1 })).collect())), "keys" => Some(Ok(crate::places::KEYS.iter().map(|k| json!({ "id": k.0, "name": k.1, "also": t(crate::places::english(k.0)) })).collect())), "zones" => Some(Ok(crate::places::ZONES.iter().map(|z| json!({ "id": z.0, "city": z.1, "place": [z.2, z.3] })).collect())), "regions" => Some(Ok(crate::places::REGIONS.iter().map(|z| json!({ "id": z.0, "name": t(z.1) })).collect())),
            "parts" => { self.parts_show(); yes } "wifi" => { self.host.wifi(b(&w)); yes } "join" => { self.host.join(s(&w["name"]), w["pass"].as_str().map(Into::into), (c as u64, id)); None } "forget" => { let k = s(&w); self.host.change(|_| {}, move || crate::host::forget(&k)); yes } "bt" => { self.host.bluetooth(b(&w)); yes } "bt.watch" => { crate::bt::watch(); self.host.look(); yes } "btdev" => { self.handle(Msg::BtDev(s(&w))); yes } "volume" => { self.host.volume(n(&w)); yes } "mute" => { self.host.mute(); yes } "mic" => { self.host.mic(n(&w)); yes } "now" => Some(Ok(crate::host::NOW.lock().unwrap().clone())), "playing" => Some(Ok(self.clients.live().map_or(Value::Null, |n| json!({ "title": n.live.title, "artist": n.live.sub, "image": n.live.image, "on": n.live.on, "app": self.apps.by_wm(&n.app) })))), "miria.write" => { self.brain_write(c, id, s(&w["how"]), s(&w["text"])); None } "miria.models" => Some(Ok(crate::models::state(self.host.sys.ram))), "miria.get" => { self.miria_get(&s(&w)); yes } "miria.stop" => { crate::models::stop(&s(&w)); yes } "miria.drop" => { crate::models::drop_it(&s(&w)); yes } "light" => { self.host.light(n(&w)); yes } "out" => { self.handle(Msg::Out(s(&w))); yes } "saver" => { self.host.saver(b(&w)); yes }
            "power" => { let k = s(&w); if k == "screen" { self.rest_now(); return yes; } if let Some(k) = ["sleep", "restart", "off", "logout"].into_iter().find(|x| *x == k) { self.set_power(k); } yes } "lock" => { self.lock_now(); yes } "shot" => { self.shot_do(crate::shot::C::All); yes } "url" => { self.open_file(&s(&w)); yes } "open" => { let p = s(&w); if self.apps.get(&p).is_some() { self.open_app(&p); } else { self.open_file(&p); } yes } "clip" => Some(Ok(json!(self.clip))), "trash" => { let k = s(&w); Some(if crate::host::trash(&k) { Ok(json!(true)) } else { Err(t("It could not be moved to the trash")) }) }
            "sound" => { crate::sound::play(["alarm", "note", "done", "error", "start", "shot", "listen", "sent", "came"].into_iter().find(|x| *x == s(&w)).unwrap_or("note")); yes } "empty_trash" => { self.handle(Msg::Conf("empty_trash_now".into(), Value::Null)); yes } "look" => Some(Ok(json!({ "dark": self.theme.dark, "accent": self.conf.accent }))), "display" => { if w["back"] == true { self.mode_back(); } else { self.mode_try = self.now + 15.0; if let Some(y) = w["hdr"].as_bool() { self.hdr = y; } else { self.display = Some(w.clone()); } } yes } "hdr" => Some(Ok(self.hdr_look())), "modes" => Some(Ok(json!(self.modes))), "miria" => { self.handle(Msg::Ask(s(&w))); yes }
            "sign" => { let give = b(&w); if !self.sign_ask(give.then_some((c, id))) { return Some(Ok(Value::Null)); } if give { None } else { yes } }
            "confirm" => { self.dialog = Some(Dialog { icon: w["icon"].as_str().unwrap_or("question.fill").into(), title: s(&w["title"]), text: s(&w["text"]), yes: w["yes"].as_str().map_or(t("OK"), Into::into), red: b(&w["red"]), go: Some(Box::new(Msg::Yes(c, id))), or: w["no"].as_str().map(|n| (n.to_string(), Box::new(Msg::Or(c, id)))), only: b(&w["only"]) }); self.about.show(true); None }
            // the account: `astra-link` answers
            // {do: look | check}: is this computer activated?
            "device" => { if w["do"] == "check" { let tx = self.host.tx.clone(); let demo = self.host.demo; self.host.job(move || { let r = if demo { std::thread::sleep(std::time::Duration::from_millis(900)); crate::host::demo_device() } else { crate::host::root("device.check", Value::Null) }; if let Ok(v) = &r { let _ = tx.send((0, 9, Ok(v.clone()))); } let _ = tx.send((c as u64, id, r)); crate::wake(); }); None } else { Some(Ok(self.device.clone())) } }
            "id" => { let d = s(&w["do"]); if d == "look" { Some(Ok(self.link.state.clone())) } else { self.link.ask(c, id, &d, w["with"].clone()).err().map(Err) } }
            // MeChat: {do, with}
            "chat" => self.link.ask(c, id, &format!("chat.{}", s(&w["do"])), w["with"].clone()).err().map(Err),
            // PetalDrop and the phone: {do, with}
            "near" => self.near_ask(c, id, &w), "phone_apps" => Some(Ok(self.apps.guests.iter().filter(|a| a.id.starts_with("phone:")).map(|a| json!({ "id": a.id, "name": a.name, "icon": a.icon })).collect())),
            "refresh" => { self.apps.forget(); self.apps.refresh(self.conf.developer, &self.conf.lang); yes } "sky" => { self.sky_get(); yes }
            // for the administrator
            "root" => { let (d, w) = (s(&w["do"]), w["with"].clone()); if d == "drivers.want" { self.chores.drivers = self.now + 5.0; } let tx = self.host.tx.clone(); let demo = self.host.demo; self.host.job(move || { let r = if demo { std::thread::sleep(std::time::Duration::from_millis(500)); if let Some(r) = crate::host::demo_admin(&d, &w) { r } else { Ok(if d == "disk.all" { serde_json::from_str(include_str!("disks.json")).unwrap() } else if let Some(v) = crate::host::demo_update(&d).or_else(|| crate::host::demo_finger(&d)).or_else(|| crate::host::demo_card(&d)).or_else(|| crate::drivers::demo_root(&d)) { v } else { json!({ "demo": d }) }) } } else { *crate::host::NOW.lock().unwrap() = Value::Null; crate::host::WORK.fetch_add(1, std::sync::atomic::Ordering::Relaxed); let r = crate::host::root_with(&d, w, &mut |n| *crate::host::NOW.lock().unwrap() = n); crate::host::WORK.fetch_sub(1, std::sync::atomic::Ordering::Relaxed); r }; let _ = tx.send((c as u64, id, r)); crate::wake(); }); None }
            "usage" => Some(Ok(self.usage_all())), "usage_forget" => { self.usage_forget(); yes }
            "notes" => Some(Ok(json!(self.notes.list.len()))), _ => Some(Err(format!("unknown: {what}"))),
        }
    }
    /// An answer has come from one of the other threads.
    pub fn answer(&mut self, c: u64, id: u32, r: Result<Value, String>) {
        self.stale = true; match (c, id) {
            (0, 1) => { match r { Ok(_) => { self.ask_pass = None; self.host.sync_demo(); if let Some(s) = &mut self.setup { s.joined(true); } } Err(e) => { self.host.sync_demo(); let word = e.contains("ecrets") || e.contains("assw") || e.contains("psk");
                self.join.1 = t(if word { "Incorrect password" } else { "Could not connect. Try again, or move closer to the router." }); if word && self.ask_pass.is_none() { self.ask_pass = Some((self.join.0.clone(), String::new(), true)); }
                if let Some(p) = &mut self.ask_pass { p.2 = true; } else if self.setup.is_none() { let n = self.join.clone(); self.notify_own("wifi-slash.fill", &n.0, &n.1); } if let Some(s) = &mut self.setup { s.joined(false); } } } }
            (0, 2) => { let ok = r.is_ok(); self.lock_answer(ok); } (0, 3) => self.setup_answer(r), (0, 9) => if self.setup.is_some() { self.setup_active(r) } else if let Ok(v) = r { self.device_is(v); }, (0, 4) => if self.dict.on { self.dictated(r) } else { self.miria_answer(r) }, (0, 5) => {} (0, 21) => if let Err(e) = r { if e != "out" { self.notify_own("warning-circle.fill", &t("Something went wrong"), &t(&e)); } }, (0, 22) => self.face_done(r), (0, 24) => if let Ok(v) = r { self.finger_says(&v); }, (0, 25) => self.parts_say(r), (0, 28) => self.id_said(r), (0, 29) => if let Ok(v) = r { self.bt_asks(&v); }, (0, 26) => self.drivers_say(r), (0, 27) => if let Ok(v) = r { self.drivers_are(v); }, (0, 23) => if let Ok(v) = r { self.phones_are(v); }, (0, 11) => self.rescue_disks(r), (0, 12) => self.rescue_done(r), (0, 13) => self.rescue_planned(r), (0, 19) => self.rescue_have(r), (0, 10) => if let Ok(v) = r { self.update_is(v); }, (0, 30) => if let Ok(v) = r { self.sleep_said(v); }, (0, 8) => if let Ok(v) = r { self.link_says(v); }, (0, 7) => if self.miria.st == crate::miria::St::Speaks { self.miria.st = crate::miria::St::Idle; },
            (0, 6) => match r { Ok(_) => { self.apps.forget(); self.apps.refresh(self.conf.developer, &self.conf.lang); } Err(e) => self.notify_own("warning.fill", &t("Something went wrong"), &e) },
            _ => { let (ok, with) = match r { Ok(v) => (true, v), Err(e) => (false, e.into()) }; self.host.sync_demo(); self.clients.send(c as u32, &ToApp::Answer { id, ok, with }); }
        }
    }
    /// A number that two devices show while they get to know each other: to be typed
    /// on a keyboard, or to be compared.
    fn bt_asks(&mut self, v: &Value) {
        let (name, code) = (s(&v["name"]), s(&v["code"])); let ask = b(&v["ask"]); self.no();
        let text = if !ask { tf("Type {} on the device, then press Enter.", &code) } else if code.is_empty() { t("This device wants to connect to this computer.") } else { format!("{}\n{code}", t("Does the other device show this number?")) };
        self.dialog = Some(Dialog { icon: "bluetooth.bold".into(), title: if ask { tf("Connect “{}”?", &name) } else { name }, text, yes: t(if ask { "Connect" } else { "OK" }), red: false, go: ask.then(|| Box::new(Msg::BtSaid(true))), or: None, only: !ask }); self.about.show(true);
    }
    pub fn sky_get(&mut self) { if self.host.demo { crate::sky::demo(&self.conf.city); self.stale = true; return; } let (c, p) = (self.conf.city.clone(), self.conf.place); let tx = self.host.tx.clone(); self.host.job(move || { crate::sky::get(&c, p); let _ = tx.send((0, 5, Ok(Value::Null))); crate::wake(); }); }
    /// Things menus ask for that are not a setting.
    pub fn special(&mut self, k: &str, v: &Value) -> bool {
        match k {
            "copy" => { let s = s(v); self.copy(s); } "quiet" => { let a = s(v); if !self.conf.quiet_apps.contains(&a) { self.conf.quiet_apps.push(a.clone()); } self.conf.save(); let m = tf("Notifications from {} are off", &self.apps.name(&a)); self.notify_own("bell-slash.fill", &m, ""); }
            "show_app" => { if let Some(a) = v.as_str() { self.show_app(a); } }
            "quiet_for" => { let m = v.as_u64().unwrap_or(0) as u32; self.quiet_for(m); }
            "limit_more" | "limit_none" => { let a = s(v); self.usage_more(&a, k == "limit_none"); }
            "desk_app" => { if let Some(p) = v.as_str().and_then(|a| self.apps.get(a)).map(|a| a.path.clone()).filter(|p| p.exists()) { let d = crate::desk::folder(); let _ = std::fs::create_dir_all(&d); let to = d.join(p.file_name().unwrap_or_default()); if to.symlink_metadata().is_err() { let _ = std::os::unix::fs::symlink(&p, &to); } self.desk_soon(); } }
            "new_folder" => self.desk_do(crate::desk::D::New),
            "empty_trash" => self.dialog("trash-full", &t("Empty the trash?"), &t("Its contents will be permanently deleted. This cannot be undone."), &t("Empty Trash"), true, Msg::Conf("empty_trash_now".into(), Value::Null)), "empty_trash_now" => { let d = crate::conf::home().join(".local/share/Trash"); if !self.host.demo { for x in ["files", "info"] { let p = d.join(x); let _ = std::fs::remove_dir_all(&p); let _ = std::fs::create_dir_all(&p); } } self.close_panels(); }
            "power_ask" => self.off_open(true),
            "ask_power" => { let k = s(v); let (i, a, b, y) = match k.as_str() { "restart" => ("arrow-clockwise.bold", t("Restart the computer?"), t("Open apps will be closed."), t("Restart")), "logout" => ("sign-out.bold", t("Log out?"), t("Open apps will be closed."), t("Log Out")), _ => ("power.bold", t("Shut down the computer?"), t("Open apps will be closed."), t("Shut Down")) }; let p = ["restart", "logout", "off"].into_iter().find(|x| *x == k).unwrap_or("off"); self.dialog(i, &a, &b, &y, false, Msg::Power(p)); }
            "about_app" => { let a = s(v); let Some(x) = self.apps.get(&a).cloned() else { return true }; let m = apkg::Apkg::open(&x.path).ok().map(|p| p.manifest); let text = m.map_or(String::new(), |m| format!("{} {}\n{}\n{}", t("Version"), m.version, m.about, m.author)); self.dialog = Some(Dialog { icon: x.icon, title: x.name, text, yes: t("OK"), red: false, go: None, or: None, only: false }); self.about.show(true); }
            "remove_app" => { let a = s(v); let Some(x) = self.apps.get(&a).cloned() else { return true }; if !x.exec.is_empty() { self.start_with("market", &format!("remove:{a}")); return true; } self.dialog(&x.icon, &tf("Remove “{}”?", &x.name), &t("The app will be deleted from this computer."), &t("Remove"), true, Msg::Conf("remove_app_now".into(), a.into())); }
            "remove_app_now" => { let a = s(v); self.close_panels(); let Some(x) = self.apps.get(&a).cloned() else { return true }; self.conf.dock.retain(|d| *d != a); self.conf.save(); if x.exec.is_empty() { let _ = std::fs::remove_file(&x.path); self.apps.forget(); self.apps.refresh(self.conf.developer, &self.conf.lang); } else { let tx = self.host.tx.clone(); self.host.job(move || { let ok = crate::host::ok("flatpak", &["uninstall", "--user", "-y", "--noninteractive", &a]); let _ = tx.send((0, 6, if ok { Ok(Value::Null) } else { Err(a) })); crate::wake(); }); } }
            _ => return false,
        } self.stale = true; true
    }
    pub fn dialog(&mut self, icon: &str, a: &str, b: &str, yes: &str, red: bool, go: Msg) { self.close_panels(); self.dialog = Some(Dialog { icon: icon.into(), title: a.into(), text: b.into(), yes: yes.into(), red, go: Some(Box::new(go)), or: None, only: false }); self.about.show(true); self.stale = true; }
}
