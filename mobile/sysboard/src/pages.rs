//! Pages of the system itself: the settings (with MyAstra and PetalDrop, which are no apps of their own here), a new
//! version of astraOS, and what the drivers of this phone can do.
use crate::acts::{Acts, Msg};
use crate::host::Sys;
use gfx::{hex, white, Color};
use tongue::t;
use ui::*;

/// As on every phone: an app stands on black (or on a light grey), not on the wallpaper, and what belongs together on a plate.
pub fn ground(dark: bool) -> Color { if dark { hex(0x000000) } else { hex(0xf2f2f7) } }
pub(crate) fn plate(d: bool) -> Color { if d { hex(0x1c1c1e) } else { white(1.0) } }
pub(crate) fn group(d: bool, v: Vec<View>) -> View { rows(d, 62.0, v) }
pub(crate) fn rows(d: bool, from: f32, v: Vec<View>) -> View { let mut c = column().gap(0.0).align(Side::Fill).fill_w(); let n = v.len(); for (i, r) in v.into_iter().enumerate() { c = c.add(r); if i + 1 < n { c = c.add(pile().fill_w().h(1.0).pad4(from, 0.0, 0.0, 0.0).add(pile().fill_w().h(1.0).bg(Tone::Line))); } } column().align(Side::Fill).add(c).bg(plate(d)).round(26.0).pad2(0.0, 4.0).fill_w() }
pub(crate) fn mark(sym: &str, c: Color, z: f32) -> View { pile().size(z, z).round(z * 0.28).bg(Fill::Down(c.lighter(0.14).into(), c.into())).add(symbol(sym, z * 0.62).col(white(1.0))) }
pub(crate) fn line(sym: &str, c: Color, name: &str, now: &str, act: u32) -> View { named(sym, c, t(name), now, act) }
pub(crate) fn named(sym: &str, c: Color, name: String, now: &str, act: u32) -> View { row().gap(13.0).fill_w().min_h(52.0).pad4(15.0, 0.0, 14.0, 0.0).press(0.985).light().tap(act).key(("line", &name)).add(mark(sym, c, 32.0)).add(text(name, 16.0).weight(500).fits().col(Tone::Text).fill_w()).add_if(!now.is_empty(), || text(now, 14.5).lines(1).col(Tone::Text2)).add_if(act != 0, || symbol("caret-right.bold", 13.0).col(Tone::Text3)) }
pub(crate) fn page(title: &str, back: Option<(&str, u32)>, h: f32, c: View) -> View { let head = column().gap(8.0).align(Side::Fill).fill_w().add_if(back.is_some(), || row().gap(5.0).hug().press(0.94).tap(back.map_or(0, |b| b.1)).pad4(0.0, 4.0, 14.0, 4.0).add(symbol("caret-left.bold", 17.0).col(Tone::Text)).add(text(t(back.map_or("", |b| b.0)), 16.0).weight(500).col(Tone::Text))).add_if(!title.is_empty(), || text(t(title), 32.0).weight(700).col(Tone::Text)); scroll(column().gap(18.0).align(Side::Fill).fill_w().min_h(h).pad4(20.0, 58.0, 20.0, 46.0).add(head).add(c)).fill() }
fn wide(d: bool, words: &str, act: u32, strong: bool) -> View { pile().fill_w().h(52.0).round(26.0).bg(if strong { Col::from(Tone::Bright) } else { plate(d).into() }).press(0.97).light().tap(act).key(("wide", words)).add(text(t(words), 16.5).weight(600).col(if strong { Col::from(white(1.0)) } else { Tone::Text.into() }).center()) }

/// Pages of the system that a word leads to, for the search.
pub fn found(w: &str) -> Vec<[String; 4]> { let w = w.to_lowercase(); if w.chars().count() < 2 { return vec![]; } [("MyAstra", "laptop.fill", "myastra"), ("PetalDrop", "flower-lotus.fill", "petal"), ("astraID", "user.fill", "astraid"), ("Miria", "sparkle.fill", "miria"), ("Updates", "arrow-clockwise.bold", "update"), ("Drivers", "puzzle-piece.fill", "drivers")].iter().map(|(n, s, p)| (t(n), s, p)).filter(|x| x.0.to_lowercase().split(' ').any(|q| q.starts_with(&w))).map(|(n, s, p)| [n, t("Settings"), s.to_string(), format!("page:{p}")]).collect() }

/// The settings: ours, then those of Android under their own names.
pub fn settings(s: &Sys, h: f32, a: &mut Acts) -> View {
    let d = s.dark; let mut go = |p: &str| a.on(Msg::Go("page".into(), p.into())); let (u, v, id, my, pd, mi) = (go("update"), go("drivers"), go("astraid"), go("myastra"), go("petal"), go("miria")); let leave = go("leave"); let mut to = |p: &str| a.on(Msg::Go("settings".into(), p.into()));
    let who = row().gap(14.0).fill_w().h(84.0).pad4(15.0, 0.0, 14.0, 0.0).press(0.985).light().tap(id).key("who").add(pile().size(56.0, 56.0).round(28.0).bg(Fill::Slant(hex(0xff4fa0).into(), hex(0x7a3cff).into())).add(symbol("user.fill", 30.0).col(white(1.0)))).add(column().gap(1.0).fill_w().add(text(if s.who.is_empty() { t("Sign in with astraID") } else { s.who.clone() }, 18.0).weight(600).lines(1).col(Tone::Text)).add(text(t("astraID, cloud and Market"), 13.0).lines(1).col(Tone::Text2))).add(symbol("caret-right.bold", 13.0).col(Tone::Text3));
    let on = |b: bool| t(if b { "On" } else { "Off" }); let mut near = vec![line("laptop.fill", hex(0xff0084), "MyAstra", &s.computer, my), line("flower-lotus.fill", hex(0x9a4dff), "PetalDrop", &on(s.petal), pd), line("sparkle.fill", hex(0xd83cc8), "Miria", "", mi)]; near.insert(0, line("wifi-high.bold", hex(0x2f8bf0), "Wi-Fi", if s.wifi { &s.net } else { "" }, to("wifi"))); near.insert(1, line("bluetooth.bold", hex(0x2f6df0), "Bluetooth", &on(s.bt), to("bt"))); if s.cell_there { near.insert(2, line("cell-signal-full.fill", hex(0x32c75a), "Mobile network", &s.carrier, to("cell"))); }
    let state = match s.rom.state.as_str() { "new" => s.rom.version.clone(), "comes" | "lays" => format!("{} %", (s.rom.far * 100.0) as u32), "ready" => t("Restart"), _ => String::new() };
    let mut safe = vec![]; if s.finger || s.finger_there { safe.push(line("fingerprint.bold", hex(0x32c75a), "Fingerprint and passcode", "", to("lock"))); } else { safe.push(line("lock-key.fill", hex(0x32c75a), "Passcode", "", to("lock"))); }
    let c = column().gap(18.0).align(Side::Fill).fill_w().add(group(d, vec![who])).add(group(d, near)).add(group(d, vec![line("arrow-clockwise.bold", hex(0x8a8a94), "Updates", &state, u), line("puzzle-piece.fill", hex(0xff9f0a), "Drivers", &if s.parts.is_empty() { String::new() } else { format!("{}", s.parts.iter().filter(|p| p.1).count()) }, v)]))
        .add(group(d, vec![line("bell.fill", hex(0xff3b30), "Notifications", "", to("notes")), line("speaker-high.fill", hex(0xff2d6b), "Sound", "", to("sound")), line("moon.fill", hex(0x5a54d8), "Focus", &on(s.focus), to("focus"))]))
        .add(group(d, vec![line("sun.fill", hex(0x2f8bf0), "Display", "", to("display")), line("image.fill", hex(0x23b0d8), "Wallpaper", "", to("wall")), line("battery-full.fill", hex(0x32c75a), "Battery", &format!("{} %", (s.battery * 100.0).round() as u32), to("battery"))])).add(group(d, safe)).add(group(d, vec![line("squares-four.fill", hex(0x5a54d8), "Apps", "", to("apps")), line("person-arms-spread.fill", hex(0x2f8bf0), "Accessibility", "", to("access")), line("gear-six.fill", hex(0x8a8a94), "All settings", "", to(""))]))
        .add_if(!s.other.is_empty(), || group(d, vec![named("arrow-u-up-left.bold", hex(0x5a5a64), tongue::tf("Back to {}", &s.other), "", leave)]));
    page("Settings", None, h, c)
}
/// The colours behind the name of the system, as on the desktop (apps/settings/src/general.lyra): purple, green and blue
/// light on nearly black, and a wide arc of glass.
fn lights(w: f32, h: f32) -> View {
    let z = w.max(h); let mut v = vec![Draw::Rect([0.0, 0.0, w, h], 0.0, Fill::One(hex(0x07060d).into()))];
    for (x, y, r, c) in [(0.10, 0.14, 0.50, 0x85298f), (0.96, 0.10, 0.50, 0x0f8f62), (0.55, 0.78, 0.52, 0x30349f)] { let (r, k) = (z * r, hex(c)); v.push(Draw::Rect([w * x - r, h * y - r, r * 2.0, r * 2.0], r, Fill::Radial([0.5, 0.5, 0.5], vec![(0.0, k.into()), (0.5, k.with_a(0.45).into()), (1.0, k.with_a(0.0).into())]))); }
    let (a, s) = (w * 0.9, h * 0.36); let r = (a * a + s * s) / (2.0 * s); let line = h * 0.085; let (x, y) = (-w * 0.04, h * 0.70 - r); v.push(Draw::Ring([x - r, y - r, r * 2.0, r * 2.0], r, line, Fill::One(white(0.09).into()))); canvas(w, h, v).size(w, h)
}
fn pill(words: &str, act: u32) -> View { pile().hug().h(48.0).pad2(30.0, 0.0).round(24.0).bg(white(1.0)).press(0.95).tap(act).key(("pill", words)).add(text(t(words), 16.0).weight(600).lines(1).col(hex(0x111114)).center()) }
fn bytes(mb: f32) -> String { if mb >= 1000.0 { format!("{} GB", tongue::dec(&format!("{:.2}", mb / 1000.0))) } else { format!("{mb:.0} MB") } }
/// A new version, on the page that the desktop has for it.
pub fn update(s: &Sys, w: f32, h: f32, a: &mut Acts) -> View {
    let (d, r) = (s.dark, &s.rom); let back = a.on(Msg::Go("page".into(), "settings".into())); let (wait, old) = (a.on(Msg::Go("page".into(), "wait".into())), a.on(Msg::Go("page".into(), "before".into()))); let mut go = |p: &str| a.on(Msg::Go("rom".into(), p.into()));
    let (w, h2) = (w - 40.0, (h * 0.66).clamp(430.0, 620.0)); let say = |a: String, b: String| column().gap(7.0).align(Side::Center).add(text(a, 20.0).weight(500).col(white(1.0)).align(Side::Center)).add_if(!b.is_empty(), || text(b, 14.0).col(white(0.69)).align(Side::Center)); let busy = matches!(r.state.as_str(), "comes" | "lays"); let off = !r.wait.is_empty();
    let (words, knob) = match r.state.as_str() {
        "comes" => (say(if r.held { t("The update is paused") } else { tongue::tf("Downloading astraOS {}", &r.version) }, String::new()).add(progress(Some(r.far)).col(white(1.0)).w((w - 60.0).min(280.0)).pad2(0.0, 5.0)).add(text(format!("{}{}", tongue::tf("{} of {}", &bytes(r.size as f32 * r.far)).replacen("{}", &bytes(r.size as f32), 1), if r.held || r.left == 0 { String::new() } else { format!(" · {}", if r.left < 2 { t("less than a minute") } else { tongue::tf("{} minutes left", &r.left.to_string()) }) }), 14.0).col(white(0.69))), Some(pill(if r.held { "Continue" } else { "Pause" }, go(if r.held { "get" } else { "hold" })))),
        "lays" => (say(tongue::tf("Installing astraOS {}", &r.version), String::new()).add(progress(Some(r.far)).col(white(1.0)).w((w - 60.0).min(280.0)).pad2(0.0, 5.0)).add(text(t("Keep the phone on. You can continue using it."), 14.0).col(white(0.69)).align(Side::Center)), None),
        "asks" => (say(t("Checking for updates…"), String::new()).add(progress(None).col(white(1.0)).w(200.0).pad2(0.0, 5.0)), None),
        "ready" => (say(t("The update is ready"), t("Restart at any time to finish the update.")), Some(pill("Restart Now", go("start")))),
        _ if off => (say(t("Updates are paused"), tongue::tf("Until {}", &r.wait)), Some(pill("Continue", go("wait 0")))),
        _ if !r.fault.is_empty() => (say(t(&r.fault), String::new()), Some(pill("Check for updates", go("check")))),
        "new" => (say(tongue::tf("astraOS {} is available", &r.version), bytes(r.size as f32)), Some(pill("Update Now", go("get")))),
        _ => (say(t("Your phone is up to date"), String::new()), Some(pill("Check for updates", go("check")))),
    };
    let name = r.here.split('.').next().filter(|x| !x.is_empty()).unwrap_or("27").to_string(); let poppins = |s: String, z: f32, k: u16| text(s, z).weight(k).col(white(1.0)).lines(1);
    let front = column().gap(0.0).align(Side::Center).fill().add(gap()).add(poppins(name, h2 * 0.29, 700).track(-0.045).lead(1.0)).add(poppins("astraOS".into(), 32.0, 600)).add(text(r.model.clone(), 15.0).lines(1).col(hex(0xd9d2f2).with_a(0.75)).pad4(0.0, 2.0, 0.0, 0.0)).add(gap()).add(words.min_h(58.0).pad2(18.0, 0.0)).add(space(16.0)).add(knob.unwrap_or_else(|| space(48.0))).add(space(h2 * 0.075));
    let mut c = column().gap(18.0).align(Side::Fill).fill_w().add(pile().size(w, h2).round(26.0).clip().add(lights(w, h2)).add(front.size(w, h2)));
    if matches!(r.state.as_str(), "new" | "comes" | "lays" | "ready") && !r.notes.is_empty() && !off { c = c.add(column().gap(8.0).align(Side::Fill).fill_w().add(text(t("What's New"), 15.0).weight(600).col(Tone::Text2).pad2(4.0, 0.0)).add(group(d, vec![text(r.notes.clone(), 15.0).lead(1.4).col(Tone::Text).fill_w().pad2(16.0, 12.0)]))); }
    let auto = go(if r.auto { "auto 0" } else { "auto 1" }); let mut v = vec![]; if !off && !busy { v.push(line("pause.fill", hex(0xff9f0a), "Pause updates", "", wait)); }
    v.push(row().gap(13.0).fill_w().min_h(52.0).pad4(15.0, 6.0, 14.0, 6.0).key("auto").add(mark("arrows-clockwise.bold", hex(0x32c75a), 32.0)).add(text(t("Check for updates automatically"), 16.0).weight(500).lines(2).col(Tone::Text).fill_w()).add(toggle(r.auto, auto))); if !r.old.is_empty() && !busy { v.push(line("clock-counter-clockwise.bold", hex(0xff9f0a), "Revert to the previous version", "", old)); }
    let small = |s: String| text(s, 13.0).lead(1.4).col(Tone::Text2).fill_w().pad2(6.0, 0.0); page("Updates", Some(("Settings", back)), h, c.add(group(d, v)).add(small(t("The current version is saved before each update, so you can always revert to it."))).add_if(!r.patch.is_empty(), || small(format!("astraOS {} · Android {} · {}", r.here, r.android, r.patch))).add(row().gap(7.0).fill_w().pad2(6.0, 0.0).add(symbol("lightning.fill", 13.0).col(Tone::Text2)).add(text(t("Updates powered by Raynet"), 13.0).col(Tone::Text2))))
}
/// How long no new version is looked for.
pub fn wait(s: &Sys, h: f32, a: &mut Acts) -> View {
    let back = a.on(Msg::Go("page".into(), "update".into())); let v = [(0, "Not now"), (7, "For 1 week"), (14, "For 2 weeks"), (30, "For 1 month")].iter().map(|(n, w)| { let k = if *n == 0 { back } else { a.on(Msg::Go("rom".into(), format!("wait {n}"))) }; row().fill_w().min_h(52.0).pad2(16.0, 0.0).press(0.985).light().tap(k).key(("wait", *n)).add(text(t(w), 16.0).weight(500).col(Tone::Text).fill_w()).add_if(*n == 0 && s.rom.wait.is_empty(), || symbol("check.bold", 17.0).col(Tone::Accent)) }).collect();
    page("Pause updates", Some(("Updates", back)), h, column().gap(18.0).align(Side::Fill).fill_w().add(rows(s.dark, 16.0, v)).add(text(t("Updates are not checked or announced until then"), 13.0).col(Tone::Text2).fill_w().pad2(6.0, 0.0)))
}
/// Back to the version before this one.
pub fn before(s: &Sys, h: f32, a: &mut Acts) -> View {
    let back = a.on(Msg::Go("page".into(), "update".into())); let yes = a.on(Msg::Go("rom".into(), "back".into())); let head = row().gap(15.0).fill_w().pad(16.0).add(mark("clock-counter-clockwise.bold", hex(0xff9f0a), 52.0)).add(column().gap(2.0).fill_w().add(text(format!("astraOS {}", s.rom.old), 20.0).weight(700).lines(1).col(Tone::Text)).add(text(t("Your files stay as they are. The phone restarts."), 14.0).col(Tone::Text2)));
    page("Revert to the previous version?", Some(("Updates", back)), h, column().gap(18.0).align(Side::Fill).fill_w().add(group(s.dark, vec![head])).add(wide(s.dark, "Go back", yes, true)))
}
/// Back to the maker's system, beside which this one runs.
pub fn leave(s: &Sys, h: f32, a: &mut Acts) -> View {
    let back = a.on(Msg::Go("page".into(), "settings".into())); let yes = a.on(Msg::Go("other".into(), String::new())); let head = row().gap(15.0).fill_w().pad(16.0).add(mark("arrow-u-up-left.bold", hex(0x5a5a64), 52.0)).add(column().gap(2.0).fill_w().add(text(s.other.clone(), 20.0).weight(700).lines(1).col(Tone::Text)).add(text(t("astraOS stays as it is, with all your things. You come back to it from its app."), 14.0).col(Tone::Text2)));
    page("", Some(("Settings", back)), h, column().gap(18.0).align(Side::Fill).fill_w().add(text(tongue::tf("Back to {}", &s.other), 32.0).weight(700).col(Tone::Text)).add(group(s.dark, vec![head])).add(wide(s.dark, "Go back", yes, true)))
}
/// What was found in this phone, and what can be done with it.
pub fn drivers(s: &Sys, h: f32, a: &mut Acts) -> View {
    let d = s.dark; let back = a.on(Msg::Go("page".into(), "settings".into())); let look = |p: &str| match p { "gpu" => ("cube.fill", 0x7a3cff), "display" => ("device-mobile.fill", 0x2f8bf0), "audio" => ("speaker-high.fill", 0xff2d6b), "touch" => ("pen-nib.fill", 0xff9f0a), "fingerprint" => ("fingerprint.bold", 0x32c75a), "camera" => ("camera.fill", 0x5a5a64), "wifi" => ("wifi-high.bold", 0x2f8bf0), "bluetooth" => ("bluetooth.bold", 0x2f6df0), "modem" => ("cell-signal-full.fill", 0x32c75a), "nfc" => ("contactless-payment.bold", 0x23b0d8), "battery" => ("battery-charging.fill", 0xff6a2a), "vibration" => ("vibrate.fill", 0x9a4dff), "sensors" => ("compass.fill", 0xff3b30), "security" => ("shield-check.fill", 0x32c75a), _ => ("smiley.fill", 0xff9f0a) };
    let v: Vec<View> = s.parts.iter().map(|(n, on, w)| { let (sym, c) = look(n); row().gap(13.0).fill_w().min_h(58.0).pad4(15.0, 0.0, 16.0, 0.0).key(("part", n)).alpha(if *on { 1.0 } else { 0.55 }).add(mark(sym, hex(c), 36.0)).add(text(t(w), 16.0).weight(600).lines(1).fill_w().col(Tone::Text)).add(symbol(if *on { "check-circle.fill" } else { "minus-circle" }, 21.0).col(if *on { hex(0x32c75a) } else { hex(0x8e8e93) })) }).collect();
    let c = if v.is_empty() { column().fill_w().add(text(t("No drivers were laid down for this phone."), 15.0).col(Tone::Text2)) } else { column().align(Side::Fill).fill_w().add(group(d, v)) }; page("Drivers", Some(("Settings", back)), h, c)
}
