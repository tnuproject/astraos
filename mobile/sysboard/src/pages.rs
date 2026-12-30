//! Pages of the system itself: the settings (with MyAstra and PetalDrop, which are no apps of their own here), a new
//! version of astraOS, and what the drivers of this phone can do.
use crate::acts::{Acts, Msg};
use crate::host::Sys;
use gfx::{hex, white, Color};
use tongue::t;
use ui::*;

/// As on every phone: an app stands on black (or on a light grey), not on the wallpaper, and what belongs together on a plate.
pub fn ground(dark: bool) -> Color { if dark { hex(0x000000) } else { hex(0xf2f2f7) } }
fn plate(d: bool) -> Color { if d { hex(0x1c1c1e) } else { white(1.0) } }
fn group(d: bool, v: Vec<View>) -> View { let mut c = column().gap(0.0).align(Side::Fill).fill_w(); let n = v.len(); for (i, r) in v.into_iter().enumerate() { c = c.add(r); if i + 1 < n { c = c.add(pile().fill_w().h(1.0).pad4(62.0, 0.0, 0.0, 0.0).add(pile().fill_w().h(1.0).bg(Tone::Line))); } } column().align(Side::Fill).add(c).bg(plate(d)).round(26.0).pad2(0.0, 4.0).fill_w() }
fn mark(sym: &str, c: Color, z: f32) -> View { pile().size(z, z).round(z * 0.28).bg(Fill::Down(c.lighter(0.14).into(), c.into())).add(symbol(sym, z * 0.62).col(white(1.0))) }
fn line(sym: &str, c: Color, name: &str, now: &str, act: u32) -> View { row().gap(13.0).fill_w().min_h(52.0).pad4(15.0, 0.0, 14.0, 0.0).press(0.985).light().tap(act).key(("line", name)).add(mark(sym, c, 32.0)).add(text(t(name), 16.0).weight(500).fits().col(Tone::Text).fill_w()).add_if(!now.is_empty(), || text(now, 14.5).lines(1).col(Tone::Text2)).add_if(act != 0, || symbol("caret-right.bold", 13.0).col(Tone::Text3)) }
fn page(title: &str, back: Option<u32>, h: f32, c: View) -> View { let head = column().gap(8.0).align(Side::Fill).fill_w().add_if(back.is_some(), || row().gap(5.0).hug().press(0.94).tap(back.unwrap_or(0)).pad4(0.0, 4.0, 14.0, 4.0).add(symbol("caret-left.bold", 17.0).col(Tone::Text)).add(text(t("Settings"), 16.0).weight(500).col(Tone::Text))).add(text(t(title), 32.0).weight(700).col(Tone::Text)); scroll(column().gap(18.0).align(Side::Fill).fill_w().min_h(h).pad4(20.0, 58.0, 20.0, 46.0).add(head).add(c)).fill() }
fn wide(d: bool, words: &str, act: u32, strong: bool) -> View { pile().fill_w().h(52.0).round(26.0).bg(if strong { Col::from(Tone::Bright) } else { plate(d).into() }).press(0.97).light().tap(act).key(("wide", words)).add(text(t(words), 16.5).weight(600).col(if strong { Col::from(white(1.0)) } else { Tone::Text.into() }).center()) }

/// The settings: ours, then those of Android under their own names.
pub fn settings(s: &Sys, h: f32, a: &mut Acts) -> View {
    let d = s.dark; let mut go = |p: &str| a.on(Msg::Go("page".into(), p.into())); let (u, v) = (go("update"), go("drivers")); let mut to = |p: &str| a.on(Msg::Go("settings".into(), p.into()));
    let who = row().gap(14.0).fill_w().h(84.0).pad4(15.0, 0.0, 14.0, 0.0).press(0.985).light().tap(to("astraid")).key("who").add(pile().size(56.0, 56.0).round(28.0).bg(Fill::Slant(hex(0xff4fa0).into(), hex(0x7a3cff).into())).add(symbol("user.fill", 30.0).col(white(1.0)))).add(column().gap(1.0).fill_w().add(text(if s.who.is_empty() { t("Sign in with astraID") } else { s.who.clone() }, 18.0).weight(600).lines(1).col(Tone::Text)).add(text(t("astraID, cloud and Market"), 13.0).lines(1).col(Tone::Text2))).add(symbol("caret-right.bold", 13.0).col(Tone::Text3));
    let on = |b: bool| t(if b { "On" } else { "Off" }); let mut near = vec![line("laptop.fill", hex(0xff0084), "MyAstra", &s.computer, to("myastra")), line("flower-lotus.fill", hex(0x9a4dff), "PetalDrop", &on(s.petal), to("petal"))]; near.insert(0, line("wifi-high.bold", hex(0x2f8bf0), "Wi-Fi", if s.wifi { &s.net } else { "" }, to("wifi"))); near.insert(1, line("bluetooth.bold", hex(0x2f6df0), "Bluetooth", &on(s.bt), to("bt"))); if s.cell_there { near.insert(2, line("cell-signal-full.fill", hex(0x32c75a), "Mobile network", &s.carrier, to("cell"))); }
    let state = match s.rom.state.as_str() { "new" => s.rom.version.clone(), "comes" => format!("{} %", (s.rom.far * 100.0) as u32), "ready" => t("Restart"), _ => String::new() };
    let mut safe = vec![]; if s.finger || s.finger_there { safe.push(line("fingerprint.bold", hex(0x32c75a), "Fingerprint and passcode", "", to("lock"))); } else { safe.push(line("lock-key.fill", hex(0x32c75a), "Passcode", "", to("lock"))); }
    let c = column().gap(18.0).align(Side::Fill).fill_w().add(group(d, vec![who])).add(group(d, near)).add(group(d, vec![line("arrow-clockwise.bold", hex(0x8a8a94), "Software update", &state, u), line("puzzle-piece.fill", hex(0xff9f0a), "Drivers", &if s.parts.is_empty() { String::new() } else { format!("{}", s.parts.iter().filter(|p| p.1).count()) }, v)]))
        .add(group(d, vec![line("bell.fill", hex(0xff3b30), "Notifications", "", to("notes")), line("speaker-high.fill", hex(0xff2d6b), "Sound", "", to("sound")), line("moon.fill", hex(0x5a54d8), "Focus", &on(s.focus), to("focus"))]))
        .add(group(d, vec![line("sun.fill", hex(0x2f8bf0), "Display", "", to("display")), line("image.fill", hex(0x23b0d8), "Wallpaper", "", to("wall")), line("battery-full.fill", hex(0x32c75a), "Battery", &format!("{} %", (s.battery * 100.0).round() as u32), to("battery"))])).add(group(d, safe)).add(group(d, vec![line("squares-four.fill", hex(0x5a54d8), "Apps", "", to("apps")), line("person-arms-spread.fill", hex(0x2f8bf0), "Accessibility", "", to("access")), line("gear-six.fill", hex(0x8a8a94), "All settings", "", to(""))]));
    page("Settings", None, h, c)
}
/// A new version: what is in it, how far it is, and the restart.
pub fn update(s: &Sys, h: f32, a: &mut Acts) -> View {
    let (d, r) = (s.dark, &s.rom); let back = a.on(Msg::Go("page".into(), "settings".into())); let mut go = |p: &str| a.on(Msg::Go("rom".into(), p.into())); let new = matches!(r.state.as_str(), "new" | "comes" | "ready"); let v = if new { &r.version } else { &r.here };
    let logo = pile().size(64.0, 64.0).round(18.0).clip().bg(Fill::Down(hex(0x2a2932).into(), hex(0x121117).into())).border(1.0, white(0.16)).add(image("logo_white").size(40.0, 40.0));
    let head = row().gap(15.0).fill_w().pad(16.0).add(logo).add(column().gap(2.0).fill_w().add(text(format!("astraOS {v}"), 20.0).weight(700).lines(1).col(Tone::Text)).add(text(match r.state.as_str() { "new" | "comes" => format!("{} MB", r.size), "ready" => t("Ready: it starts with the next restart"), "asks" => t("Looking for a new version…"), _ => t("astraOS is up to date") }, 13.5).col(Tone::Text2)));
    let mut c = column().gap(16.0).align(Side::Fill).fill_w().add(group(d, vec![head]));
    if !r.fault.is_empty() { c = c.add(row().gap(10.0).fill_w().pad2(6.0, 0.0).add(symbol("warning.fill", 19.0).col(hex(0xff9f0a))).add(text(t(&r.fault), 14.0).col(Tone::Text2).fill_w())); }
    if new && !r.notes.is_empty() { c = c.add(group(d, vec![text(r.notes.clone(), 15.0).lead(1.4).col(Tone::Text).fill_w().pad2(16.0, 13.0)])); }
    c = match r.state.as_str() {
        "new" => c.add(wide(d, "Download and install", go("get"), true)), "ready" => c.add(wide(d, "Restart now", go("start"), true)),
        "comes" => c.add(column().gap(9.0).align(Side::Fill).fill_w().pad2(4.0, 0.0).add(progress(Some(r.far)).fill_w()).add(row().fill_w().add(text(t(if r.far < 0.8 { "Downloading…" } else { "Getting the new version ready…" }), 13.5).col(Tone::Text2)).add(gap()).add(text(format!("{} %", (r.far * 100.0) as u32), 13.5).digits().col(Tone::Text2))).add(space(4.0)).add(wide(d, "Stop", go("stop"), false))),
        "asks" => c, _ => c.add(wide(d, "Look for a new version", go("check"), false)) };
    let small = |s: String| text(s, 12.5).lead(1.4).col(Tone::Text2).fill_w().pad2(6.0, 0.0); if !r.patch.is_empty() { c = c.add(small(format!("astraOS {} · Android {} · {}", r.here, r.android, r.patch))); }
    page("Software update", Some(back), h, c.add(small(t("The drivers of this phone, your apps and your files stay as they are. If a new version does not start, the one before comes back by itself."))).add(row().gap(7.0).fill_w().pad2(6.0, 0.0).add(symbol("lightning.fill", 13.0).col(Tone::Text2)).add(text(t("Updates powered by Raynet"), 12.5).col(Tone::Text2))))
}
/// What was found in this phone, and what can be done with it.
pub fn drivers(s: &Sys, h: f32, a: &mut Acts) -> View {
    let d = s.dark; let back = a.on(Msg::Go("page".into(), "settings".into())); let look = |p: &str| match p { "Aurora" => ("cube.fill", 0x7a3cff), "Prisma" => ("device-mobile.fill", 0x2f8bf0), "Echo" => ("speaker-high.fill", 0xff2d6b), "Feather" => ("pen-nib.fill", 0xff9f0a), "Whorl" => ("fingerprint.bold", 0x32c75a), "Iris" => ("camera.fill", 0x5a5a64), "Halo" => ("wifi-high.bold", 0x2f8bf0), "Fang" => ("bluetooth.bold", 0x2f6df0), "Relay" => ("cell-signal-full.fill", 0x32c75a), "Tap" => ("contactless-payment.bold", 0x23b0d8), "Ember" => ("battery-charging.fill", 0xff6a2a), "Pulse" => ("vibrate.fill", 0x9a4dff), "Compass" => ("compass.fill", 0xff3b30), "Vault" => ("shield-check.fill", 0x32c75a), _ => ("smiley.fill", 0xff9f0a) };
    let v: Vec<View> = s.parts.iter().map(|(n, on, w)| { let (sym, c) = look(n); row().gap(13.0).fill_w().min_h(58.0).pad4(15.0, 0.0, 16.0, 0.0).key(("part", n)).alpha(if *on { 1.0 } else { 0.55 }).add(mark(sym, hex(c), 36.0)).add(column().gap(0.0).fill_w().add(text(n.clone(), 16.0).weight(600).lines(1).col(Tone::Text)).add(text(t(w), 13.0).lines(1).col(Tone::Text2))).add(symbol(if *on { "check-circle.fill" } else { "minus-circle" }, 21.0).col(if *on { hex(0x32c75a) } else { hex(0x8e8e93) })) }).collect();
    let c = if v.is_empty() { column().fill_w().add(text(t("No drivers were laid down for this phone."), 15.0).col(Tone::Text2)) } else { column().align(Side::Fill).fill_w().add(group(d, v)) }; page("Drivers", Some(back), h, c)
}
