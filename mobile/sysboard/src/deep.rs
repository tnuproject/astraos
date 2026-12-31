//! The pages behind the settings. What there is to be set, and how it stands, is said by the phone (`Deep.kt`), one page at a
//! time; what it looks like is said here, once for all of them. A page is called by its way: "x>apps>app org.example".
use crate::acts::{Acts, Msg};
use crate::pages::{mark, page, plate, rows};
use gfx::{hex, white};
use std::collections::HashMap;
use ui::*;

#[derive(Clone, PartialEq, Debug, Default, serde::Serialize, serde::Deserialize)] #[serde(default)]
pub struct Deep { pub page: String, pub title: String, pub groups: Vec<Group> }
#[derive(Clone, PartialEq, Debug, Default, serde::Serialize, serde::Deserialize)] #[serde(default)]
pub struct Group { pub head: String, pub foot: String, pub items: Vec<Item> }
/// One line. `kind`: "switch", "go" (a page deeper, called `id`), "act" (something is done), "pick" (one of several), "slide",
/// "info", "text" and "word" (written; `v`: at least so many letters), "ask" (done only when it is said twice), "hero" (what the page
/// is about), "bar" (`parts` of a whole), "pics" (pictures to choose from), "busy".
#[derive(Clone, PartialEq, Debug, Default, serde::Serialize, serde::Deserialize)] #[serde(default)]
pub struct Item { pub id: String, pub kind: String, pub name: String, /// a name of its own, that is not put into another language
    pub raw: bool, pub note: String, pub now: String, pub on: bool, pub v: f32, pub sym: String, pub col: u32, /// the picture of an app
    pub icon: String, pub red: bool, pub parts: Vec<(f32, u32, String, String)>, pub pics: Vec<(String, String, bool)> }

/// So many steps from the first page.
pub fn depth(p: &str) -> usize { if p == "x>enter" || p == "x>google" { 2 } else if p.starts_with("x>") { p.matches('>').count() } else { match p { "settings" => 0, "wait" | "before" => 2, _ => 1 } } }
pub fn parent(p: &str) -> String { match p.rsplit_once('>') { Some(("x", "enter" | "google")) => "astraid".into(), Some(("x", _)) | None => "settings".into(), Some((a, _)) => a.into() } }
/// What the phone calls it.
pub fn key(p: &str) -> Option<&str> { p.strip_prefix("x>").map(|p| p.rsplit('>').next().unwrap_or(p)) }
/// Names that are known before the phone has answered (so that the page does not come in without one).
fn title(k: &str) -> &'static str {
    match k { "settings" => "Settings", "wifi" => "Wi-Fi", "bt" => "Bluetooth", "cell" => "Mobile network", "spot" => "Personal hotspot", "lock" => "Passcode", "keys" => "Passwords", "keynew" => "Add a password", "notes" => "Notifications", "sound" => "Sound", "focus" => "Focus", "display" => "Display", "wall" => "Wallpaper", "battery" => "Battery", "apps" => "Apps", "access" => "Accessibility", "general" => "General", "vpn" => "VPN and DNS", "privacy" => "Privacy",
        "astraid" => "astraID", "enter" => "Apps with your astraID", "google" => "Google account", "about" => "About", "store" => "Storage", "clock" => "Date & Time", "lang" => "Language", "region" => "Country or region", "zone" => "Time Zone", "defaults" => "Default apps", "tools" => "For developers", "off" => "Turn the screen off after", "tone ring" => "Ringtone", "tone note" => "Notification sound", "tone alarm" => "Alarm sound", "colours" => "Colour filters", "kind" => "Network type", "keyboard" => "Keyboard", "writes" => "Languages", _ => "" }
}
/// Into the language; what stands behind the marks is put into the places that the word has for it.
pub fn t(s: &str) -> String { let mut v = s.split('\u{1f}'); let mut o = tongue::t(v.next().unwrap_or("")); for x in v { o = o.replacen("{}", x, 1); } o }
fn say(i: &Item) -> String { if i.raw { i.name.clone() } else { t(&i.name) } }

pub fn view(d: &Deep, p: &str, dark: bool, h: f32, wrote: &HashMap<String, String>, sure: &str, a: &mut Acts) -> View {
    let k = key(p).unwrap_or(""); let here = d.page == k; let up = parent(p); let back = a.on(Msg::Go("page".into(), up.clone())); let before = title(key(&up).unwrap_or(&up)); let head = if here && !d.title.is_empty() { t(&d.title) } else { t(title(k)) };
    let mut c = column().gap(18.0).align(Side::Fill).fill_w();
    if here { for (n, g) in d.groups.iter().enumerate() { let mut b = column().gap(8.0).align(Side::Fill).fill_w().key(("group", n, &g.head)).add_if(!g.head.is_empty(), || text(t(&g.head), 15.0).weight(600).col(Tone::Text2).pad2(4.0, 0.0));
        let left = g.items.iter().any(|i| !i.sym.is_empty() && i.kind != "slide" && i.kind != "hero"); let faces = g.items.iter().any(|i| !i.icon.is_empty() && i.kind != "hero"); let mut lines = vec![];
        for i in &g.items { match i.kind.as_str() { "hero" => b = b.add(hero(i, dark)), "pics" => b = b.add(pics(i, a)), _ => lines.push(line(i, p, wrote, sure, a)) } }
        if !lines.is_empty() { b = b.add(rows(dark, if faces { 68.0 } else if left { 62.0 } else { 16.0 }, lines)); }
        c = c.add(b.add_if(!g.foot.is_empty(), || text(t(&g.foot), 13.0).lead(1.4).col(Tone::Text2).fill_w().pad2(6.0, 0.0)));
    } }
    page(&head, Some((if before.is_empty() { "Back" } else { before }, back)), h, c)
}
fn face(i: &Item) -> Option<View> { if !i.icon.is_empty() { Some(image(i.icon.clone()).size(40.0, 40.0)) } else if !i.sym.is_empty() { Some(mark(&i.sym, hex(if i.col == 0 { 0x8a8a94 } else { i.col }), 32.0)) } else { None } }
fn hero(i: &Item, dark: bool) -> View {
    let big = if i.icon == "astra" { pile().size(76.0, 76.0).round(20.0).bg(hex(0x0b0a12)).border(0.7, white(0.14)).add(image("logo_white").size(56.0, 20.0)) } else if !i.icon.is_empty() { image(i.icon.clone()).size(76.0, 76.0) } else { mark(&i.sym, hex(if i.col == 0 { 0x8a8a94 } else { i.col }), 64.0) };
    column().gap(8.0).align(Side::Center).fill_w().pad4(18.0, 24.0, 18.0, 22.0).round(26.0).bg(plate(dark)).add(big).add(space(2.0)).add(text(say(i), 23.0).weight(700).lines(2).col(Tone::Text).center()).add_if(!i.note.is_empty(), || text(t(&i.note), 14.5).lead(1.35).col(Tone::Text2).center().max_w(300.0)).add_if(i.v > 0.0, || progress(Some(i.v.min(1.0))).col(hex(if i.col == 0 { 0xff0084 } else { i.col })).w(230.0).pad4(0.0, 8.0, 0.0, 0.0))
}
fn pics(i: &Item, a: &mut Acts) -> View {
    let mut g = columns(3).gap(11.0).fill_w(); for (id, pic, on) in &i.pics { let act = a.on(Msg::Go("deep".into(), format!("do {} {id}", i.id))); let mut v = pile().fill_w().h(196.0).round(20.0).clip().press(0.96).tap(act).key(("pic", id)); let mut p = image(pic.clone()).fill(); if let Kind::Image { fit, .. } = &mut p.kind { *fit = Fit::Cover; } v = v.add(p); if *on { v = v.add(column().fill().align(Side::End).spread(Spread::End).pad(9.0).add(pile().size(26.0, 26.0).round(13.0).bg(hex(0xff0084)).add(symbol("check.bold", 14.0).col(white(1.0))))).border(3.0, hex(0xff0084)); } g = g.add(v); } g
}
fn line(i: &Item, p: &str, wrote: &HashMap<String, String>, sure: &str, a: &mut Acts) -> View {
    let does = |a: &mut Acts, x: &str| a.on(Msg::Go("deep".into(), format!("do {}{}{x}", i.id, if x.is_empty() { "" } else { " " }))); let ink = if i.red { Col::from(Tone::Alarm) } else { Tone::Text.into() }; let tall = if i.icon.is_empty() { 52.0 } else { 60.0 };
    let words = |ink: Col| column().gap(1.0).fill_w().align(Side::Fill).add(text(say(i), 16.0).weight(500).lines(2).col(ink)).add_if(!i.note.is_empty(), || text(t(&i.note), 13.0).lead(1.3).lines(5).col(Tone::Text2));
    let base = || row().gap(if i.icon.is_empty() { 13.0 } else { 12.0 }).fill_w().min_h(tall).pad4(if i.icon.is_empty() && i.sym.is_empty() { 16.0 } else { 15.0 }, 7.0, 14.0, 7.0).key(("item", &i.id, &i.name)).kids(face(i)); let now = |v: View| v.add_if(!i.now.is_empty(), || text(t(&i.now), 14.5).lines(1).col(Tone::Text2).max_w(170.0));
    match i.kind.as_str() {
        "switch" => { let act = does(a, if i.on { "0" } else { "1" }); base().add(words(ink)).add(toggle(i.on, act)) }
        "go" => { let act = a.on(Msg::Go("page".into(), format!("{p}>{}", i.id))); now(base().press(0.985).light().tap(act).add(words(ink))).add(symbol("caret-right.bold", 13.0).col(Tone::Text3)) }
        "act" => { let act = does(a, ""); now(base().press(0.985).light().tap(act).add(words(if i.red { ink } else if i.now.is_empty() && i.sym.is_empty() && i.icon.is_empty() { Tone::Accent.into() } else { ink }))) }
        "pick" => { let act = does(a, "1"); let v = base().press(0.985).light().tap(act).add(words(ink)); now(v).add_if(i.on, || symbol("check.bold", 17.0).col(Tone::Accent).trans(Trans::Zoom).key("on")) }
        "busy" => base().add(words(Tone::Text2.into())).add(ring(None, 20.0).col(Tone::Text2)),
        "slide" => { let act = a.slide(&i.id); let s = if i.sym.is_empty() { "sun" } else { &i.sym }; let (low, high) = match s { "speaker" => ("speaker-low.fill", "speaker-high.fill"), "text" => ("text-aa", "text-aa.fill"), "moon" => ("moon", "moon.fill"), "sun" => ("sun-dim.fill", "sun.fill"), x => (x, x) };
            column().gap(7.0).align(Side::Fill).fill_w().pad4(16.0, 12.0, 16.0, 13.0).key(("item", &i.id)).add_if(!i.name.is_empty(), || row().fill_w().add(text(say(i), 16.0).weight(500).lines(1).col(Tone::Text).fill_w()).add_if(!i.now.is_empty(), || text(t(&i.now), 14.0).col(Tone::Text2))).add(row().gap(12.0).fill_w().h(30.0).add(symbol(low, 18.0).col(Tone::Text2)).add(slider(i.v, act).fill_w()).add(symbol(high, 21.0).col(Tone::Text2))) }
        "text" | "word" => { let v = wrote.get(&i.id).cloned().unwrap_or_else(|| i.now.clone()); let ok = v.trim().chars().count() >= (i.v as usize).max(1) && wrote.contains_key(&i.id); let send = if ok { a.on(Msg::Go("deep".into(), format!("send {}", i.id))) } else { 0 }; let mut f = field(v, say(i), a.write(&i.id)).fill_w(); if let Kind::Field { secret, bare, size, .. } = &mut f.kind { *secret = i.kind == "word"; *bare = true; *size = 16.0; } if i.on { f = f.focus(); }
            row().gap(10.0).fill_w().min_h(54.0).pad4(16.0, 6.0, 8.0, 6.0).key(("item", &i.id)).add(f).add(pile().size(38.0, 38.0).round(19.0).bg(if ok { Col::from(Tone::Bright) } else { Tone::Field.into() }).press(if ok { 0.9 } else { 1.0 }).tap(send).add(symbol("arrow-right.bold", 17.0).col(if ok { Col::from(white(1.0)) } else { Tone::Text3.into() }))) }
        "ask" => { if sure != i.id { let act = a.on(Msg::Go("deep".into(), format!("sure {}", i.id))); return now(base().press(0.985).light().tap(act).add(column().gap(1.0).fill_w().add(text(say(i), 16.0).weight(500).lines(2).col(ink)))); }
            let no = a.on(Msg::Go("deep".into(), "sure ".into())); let yes = does(a, "1"); let pill = |w: &str, act: u32, red: bool| pile().fill_w().h(44.0).round(22.0).bg(if red { Col::from(hex(0xe5372e)) } else { Tone::Field.into() }).press(0.96).tap(act).key(("sure", w)).add(text(t(w), 15.5).weight(600).lines(1).fits().col(if red { Col::from(white(1.0)) } else { Tone::Text.into() }).center());
            column().gap(12.0).align(Side::Fill).fill_w().pad4(16.0, 13.0, 16.0, 14.0).key(("item", &i.id)).add(text(say(i), 16.0).weight(600).col(Tone::Text)).add_if(!i.note.is_empty(), || text(t(&i.note), 14.0).lead(1.35).col(Tone::Text2)).add(row().gap(10.0).fill_w().add(pill("Cancel", no, false)).add(pill(if i.now.is_empty() { "Continue" } else { &i.now }, yes, i.red))) }
        "bar" => { let mut b = row().gap(2.0).fill_w().h(18.0).round(6.0).clip().bg(Tone::Field); for (f, c, _, _) in &i.parts { if *f > 0.004 && *c != 0 { b = b.add(pile().w((f * 330.0).max(3.0)).h(18.0).bg(hex(*c))); } }
            let mut v = column().gap(13.0).align(Side::Fill).fill_w().pad4(16.0, 15.0, 16.0, 15.0).key(("item", &i.id)).add(row().fill_w().add(text(say(i), 16.0).weight(600).col(Tone::Text).fill_w()).add(text(i.now.clone(), 14.0).col(Tone::Text2))).add(b); for (_, c, n, w) in &i.parts { v = v.add(row().gap(9.0).fill_w().add(pile().size(10.0, 10.0).round(5.0).bg(if *c == 0 { Col::from(Tone::Field) } else { hex(*c).into() })).add(text(t(n), 14.5).col(Tone::Text).fill_w()).add(text(w.clone(), 14.0).col(Tone::Text2))); } v }
        _ => base().add(if i.note.is_empty() { text(say(i), 16.0).weight(500).lines(1).col(Tone::Text) } else { words(ink) }).add_if(i.note.is_empty(), gap).add_if(!i.now.is_empty(), || text(t(&i.now), 14.5).lines(2).col(Tone::Text2).align(Side::End).max_w(230.0)),
    }
}
/// It is seen at once; the phone says a moment later whether it is so.
pub fn flip(d: &mut Deep, what: &str) {
    let (id, v) = what.split_once(' ').unwrap_or((what, "")); for g in &mut d.groups { let one = g.items.iter().position(|i| i.id == id && i.kind == "pick"); for (n, i) in g.items.iter_mut().enumerate() { match i.kind.as_str() { "switch" if i.id == id => i.on = v == "1", "pick" if one.is_some() => i.on = one == Some(n), "slide" if i.id == id => if let Ok(x) = v.parse() { i.v = x; }, "pics" if i.id == id => for p in &mut i.pics { p.2 = p.0 == v; }, _ => {} } } }
}
/// What a phone would say, where there is none (`Demo`).
pub fn sample(k: &str) -> Deep {
    let i = |kind: &str, id: &str, name: &str| Item { kind: kind.into(), id: id.into(), name: name.into(), ..Default::default() }; let on = |x: Item| Item { on: true, ..x }; let now = |x: Item, n: &str| Item { now: n.into(), ..x }; let sym = |x: Item, s: &str, c: u32| Item { sym: s.into(), col: c, ..x }; let raw = |x: Item| Item { raw: true, ..x }; let v = |x: Item, v: f32| Item { v, ..x }; let note = |x: Item, n: &str| Item { note: n.into(), ..x }; let red = |x: Item| Item { red: true, ..x }; let app = |x: Item, n: &str| Item { icon: n.into(), raw: true, ..x };
    let g = |head: &str, items: Vec<Item>, foot: &str| Group { head: head.into(), foot: foot.into(), items }; let (title, groups) = match k {
        "wifi" => ("Wi-Fi", vec![g("", vec![on(i("switch", "on", "Wi-Fi"))], ""), g("Networks", vec![now(raw(sym(i("go", "net Casa", "Casa"), "wifi-high.bold", 0x2f8bf0)), "Connected"), raw(sym(i("go", "net Vicini", "Vicini"), "wifi-medium.bold", 0x8a8a94)), raw(sym(i("act", "join Bar", "Bar Centrale"), "wifi-low.bold", 0x8a8a94))], "")]),
        "net Vicini" => ("Vicini", vec![g("", vec![Item { v: 8.0, ..on(i("word", "join", "Password")) }], ""), g("", vec![now(i("info", "", "Security"), "WPA3")], "")]),
        "bt" => ("Bluetooth", vec![g("", vec![on(i("switch", "on", "Bluetooth"))], "Other devices can see this phone while this page is open."), g("My devices", vec![now(raw(sym(i("go", "dev 1", "Auricolari"), "headphones.fill", 0x2f6df0)), "82 %"), raw(sym(i("go", "dev 2", "Tastiera"), "keyboard.fill", 0x8a8a94))], ""), g("Nearby", vec![i("busy", "", "Looking for devices…")], "")]),
        "display" => ("Display", vec![g("Appearance", vec![i("pick", "light", "Light"), on(i("pick", "dark", "Dark"))], ""), g("Brightness", vec![v(sym(i("slide", "bright", ""), "sun", 0), 0.6), on(i("switch", "auto", "Adjust automatically"))], ""), g("", vec![i("switch", "night", "Night light"), v(sym(i("slide", "warm", "Warmth"), "moon", 0), 0.4)], "Fewer blue tones are easier on the eyes in the evening."), g("", vec![now(i("go", "off", "Turn the screen off after"), "30 seconds"), on(i("switch", "smooth", "Smooth motion")), i("switch", "turn", "Rotate automatically")], ""), g("Text size", vec![v(sym(i("slide", "text", ""), "text", 0), 0.35)], "")]),
        "battery" => ("Battery", vec![g("", vec![Item { v: 0.82, col: 0x32c75a, sym: "battery-high.fill".into(), ..raw(note(i("hero", "", "82 %"), "About 9 hours left")) }], ""), g("", vec![i("switch", "saver", "Power saving")], "Apps rest in the background, and the screen gets a little darker."), g("Since the last charge", vec![now(app(i("info", "", "Market"), "market"), "24 %"), now(app(i("info", "", "Music"), "music"), "11 %")], "")]),
        "apps" => ("Apps", vec![g("", vec![i("go", "defaults", "Default apps")], ""), g("Installed", vec![now(app(i("go", "app music", "Music"), "music"), "48 MB"), now(app(i("go", "app notes", "Notes"), "notes"), "12 MB"), now(app(i("go", "app mechat", "MeChat"), "mechat"), "96 MB")], "")]),
        "app music" => ("Music", vec![g("", vec![app(note(i("hero", "", "Music"), "Version 27.1.2"), "music")], ""), g("", vec![i("act", "open", "Open"), on(i("switch", "notes", "Notifications"))], ""), g("May use", vec![on(sym(i("switch", "may 1", "Photos and media"), "images-square.fill", 0x7f63e8)), sym(i("switch", "may 2", "Microphone"), "microphone.fill", 0xff9f0a)], ""), g("Storage", vec![now(i("info", "", "App"), "38 MB"), now(i("info", "", "Its data"), "10 MB"), now(note(red(i("ask", "wipe", "Delete its data")), "Everything that this app has saved on the phone is deleted."), "Delete")], ""), g("", vec![now(note(red(i("ask", "away", "Uninstall")), "The app and its data are removed from the phone."), "Uninstall")], "")]),
        "store" => ("Storage", vec![g("", vec![Item { parts: vec![(0.32, 0x2f8bf0, "Apps".into(), "82 GB".into()), (0.18, 0x7f63e8, "Photos and media".into(), "46 GB".into()), (0.09, 0x8a8a94, "astraOS and the rest".into(), "23 GB".into()), (0.41, 0, "Free".into(), "105 GB".into())], ..now(raw(i("bar", "", "256 GB")), "") }], "")]),
        "keys" => ("Passwords", vec![g("", vec![sym(i("go", "keynew", "Add a password"), "plus.bold", 0x32c75a)], "They are kept on this phone alone, closed with a key that never leaves it. The keyboard offers them where they belong."), g("", vec![note(raw(sym(i("go", "keyone a", "example.org"), "globe.bold", 0x2f8bf0)), "anna@example.org"), note(raw(sym(i("go", "keyone b", "forum.example.net"), "globe.bold", 0x2f8bf0)), "anna_r"), note(app(i("go", "keyone c", "MeChat"), "mechat"), "anna")], "")]),
        "keyone a" => ("example.org", vec![g("", vec![raw(sym(i("hero", "", "example.org"), "globe.bold", 0x2f8bf0))], ""), g("", vec![now(i("act", "user", "Name"), "anna@example.org"), now(i("act", "word", "Password"), "••••••••"), i("act", "show", "Show it")], ""), g("", vec![i("act", "user", "Copy the name"), i("act", "word", "Copy the password")], "What is copied is forgotten after a minute."), g("Belongs to", vec![now(raw(i("info", "", "example.org")), "Site")], ""), g("", vec![Item { red: true, ..note(now(i("ask", "drop", "Delete this password"), "Delete"), "It is gone from this phone, and nobody else has it.") }], "")]),
        "vpn" => ("VPN and DNS", vec![g("", vec![Item { note: "Apps for a VPN are on the Market. A key at the top of the screen shows when one is connected.".into(), ..sym(i("hero", "", "No VPN app"), "key.fill", 0x2f6df0) }], ""), g("Private DNS", vec![i("pick", "auto", "Automatic"), i("pick", "off", "Off"), Item { on: true, ..i("pick", "own", "A provider you choose") }], "Which site is where is asked encrypted, so that nobody on the way sees what you visit."), g("", vec![Item { v: 1.0, now: "dns.example.com".into(), ..i("text", "name", "dns.example.com") }], "")]),
        "general" => ("General", vec![g("", vec![sym(i("go", "about", "About"), "info.fill", 0x8a8a94), sym(i("go", "store", "Storage"), "hard-drives.fill", 0x8a8a94)], ""), g("", vec![now(sym(i("go", "lang", "Language"), "translate.bold", 0x2f8bf0), "Italiano"), sym(i("go", "clock", "Date & Time"), "clock.fill", 0xff9f0a)], "")]),
        "wall" => ("Wallpaper", vec![g("", vec![Item { pics: ["wallpaper", "aurora", "bloom", "dune", "graphite", "tide", "nebula", "pride"].iter().enumerate().map(|(n, w)| (w.to_string(), format!("wallpapers/{w}_dark.png"), n == 0)).collect(), ..i("pics", "take", "") }], "They turn light or dark with the rest of the phone."), g("", vec![i("act", "photo", "Choose a photo…")], "")]),
        _ => ("", vec![]) }; Deep { page: k.into(), title: title.into(), groups }
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn ways() { assert_eq!((depth("settings"), depth("update"), depth("x>wifi"), depth("x>apps>app a.b")), (0, 1, 1, 2)); assert_eq!((parent("x>wifi").as_str(), parent("x>apps>app a.b").as_str(), parent("update").as_str()), ("settings", "x>apps", "settings")); assert_eq!(key("x>apps>app a.b"), Some("app a.b")); assert_eq!(key("update"), None); }
    #[test] fn seen_at_once() { let i = |k: &str, id: &str, on: bool| Item { kind: k.into(), id: id.into(), on, ..Default::default() }; let mut d = Deep { groups: vec![Group { items: vec![i("switch", "a", false), i("pick", "b", true), i("pick", "c", false)], ..Default::default() }], ..Default::default() }; flip(&mut d, "a 1"); flip(&mut d, "c 1"); let v: Vec<bool> = d.groups[0].items.iter().map(|i| i.on).collect(); assert_eq!(v, [true, false, true]); }
}
