//! MyAstra, PetalDrop and the astraID as parts of the system: pages of the settings, and the sheet that comes up when somebody
//! sends something. The work itself (lines to the server and to one's computers) is done by a part without a face, phone/app
//! built as "system"; what it says of itself is `host::Beside`, and what is wanted of it goes out as "beside".
use crate::acts::{Acts, Msg};
use crate::host::{Beside, Drop, Near, Sys};
use crate::pages::{group, line, mark, page, plate, rows};
use gfx::{hex, white, Color};
use tongue::{t, tf};
use ui::*;

const PINK: u32 = 0xff0084;
const PLUM: u32 = 0x7f63e8;
fn go(a: &mut Acts, x: &str) -> u32 { a.on(Msg::Go("beside".into(), x.into())) }
/// "3.4 MB", as it is written here.
pub fn size(b: u64) -> String { let k = b as f64; let (v, u) = if k >= 1e9 { (k / 1e9, "GB") } else if k >= 1e6 { (k / 1e6, "MB") } else { (k / 1e3, "kB") }; format!("{} {u}", if v >= 100.0 || u == "kB" { format!("{v:.0}") } else { tongue::dec(&format!("{v:.1}")) }) }
fn small(s: String) -> View { text(s, 13.0).lead(1.4).col(Tone::Text2).fill_w().pad2(6.0, 0.0) }
fn head(s: &str) -> View { text(t(s), 15.0).weight(600).col(Tone::Text2).pad2(4.0, 0.0) }
fn knob(d: bool, sym: &str, words: &str, strong: bool, act: u32) -> View { let c = if strong { Col::from(white(1.0)) } else { Tone::Text.into() }; row().gap(9.0).fill_w().h(50.0).round(25.0).spread(Spread::Center).bg(if strong { Col::from(Tone::Bright) } else { plate(d).into() }).press(0.97).light().tap(act).key(("knob", words)).add(symbol(sym, 19.0).col(c.clone())).add(text(t(words), 16.0).weight(600).lines(1).col(c)) }
/// One thing the phone does for the computer. What Android has not allowed yet is asked for first.
fn thing(s: &Beside, k: &str, sym: &str, c: u32, name: &str, what: &str, a: &mut Acts) -> View {
    let may = s.may.iter().any(|x| x == k); let on = s.want.iter().any(|x| x == k); let end = if may { toggle(on, go(a, &format!("want {k} {}", !on as u8))) } else { pile().hug().h(32.0).pad2(15.0, 0.0).round(16.0).bg(Tone::Field).press(0.94).tap(go(a, &format!("allow {k}"))).add(text(t("Allow"), 14.0).weight(600).col(hex(PINK)).center()) };
    row().gap(13.0).fill_w().min_h(62.0).pad4(15.0, 9.0, 14.0, 9.0).key(("thing", k)).add(mark(sym, hex(c), 32.0)).add(column().gap(1.0).fill_w().add(text(t(name), 16.0).weight(500).lines(1).col(Tone::Text)).add(text(t(what), 12.5).lead(1.3).lines(4).col(Tone::Text2))).add(end)
}
fn shape(kind: &str) -> &'static str { match kind { "phone" => "device-mobile.fill", "tablet" => "device-tablet.fill", _ => "laptop.fill" } }

pub fn myastra(s: &Sys, h: f32, a: &mut Acts) -> View {
    let (d, b) = (s.dark, &s.beside); let back = a.on(Msg::Go("page".into(), "settings".into())); let there = !s.computer.is_empty(); let mut c = column().gap(18.0).align(Side::Fill).fill_w();
    let (one, two) = if s.who.is_empty() { (t("Your phone and your computer, together."), t("Calls and notifications on your computer, quick file transfers, and the same contacts and photos on both.")) } else if there { (s.computer.clone(), t("Connected")) } else { (t("No computer connected"), if b.on { t("Turn on your astraOS computer and sign in with the same astraID.") } else { t("Connecting…") }) };
    c = c.add(row().gap(15.0).fill_w().pad(16.0).round(26.0).bg(plate(d)).add(pile().size(54.0, 54.0).round(16.0).bg(Tone::Field).add(symbol("laptop.fill", 31.0).col(if there { Tone::Text } else { Tone::Text2 }))).add(column().gap(2.0).fill_w().add(text(one, 17.0).weight(600).lines(3).col(Tone::Text)).add(row().gap(6.0).fill_w().add_if(there && b.on, || pile().size(7.0, 7.0).round(3.5).bg(hex(0x32c75a))).add(text(two, 13.5).lead(1.3).col(Tone::Text2).fill_w()))));
    if s.who.is_empty() { let act = a.on(Msg::Go("page".into(), "astraid".into())); return page("MyAstra", Some(("Settings", back)), h, c.add(knob(d, "user-circle.fill", "Sign in with astraID", true, act))); }
    if there { let send = a.on(Msg::Go("page".into(), "petal".into())); c = c.add(column().gap(10.0).align(Side::Fill).fill_w().add(knob(d, "paper-plane-tilt.fill", "Send files", true, send)).add(knob(d, "cursor-click.fill", "Control the computer", false, go(a, "hand")))); }
    let mut v = vec![
        thing(b, "notes", "bell.fill", 0xff3b30, "Notifications", "Read, dismiss and answer them on the computer.", a), thing(b, "calls", "phone.fill", 0x32c75a, "Calls", "See who is calling, answer or decline from the computer.", a),
        thing(b, "contacts", "address-book.fill", 0xef9330, "Contacts", "The same contacts on phone and computer.", a), thing(b, "photos", "images-square.fill", PLUM, "Photos", "Your photos and videos appear in Photos on the computer. They are not stored on our servers.", a),
        thing(b, "screen", "screencast.fill", 0x3b82ec, "Phone screen", "View this screen in a window. The phone asks every time.", a), thing(b, "sound", "speaker-high.fill", 0xe0457b, "Sound of the phone", "Hear on the computer what this phone plays. The microphone is not used.", a),
        thing(b, "touch", "cursor-click.fill", 0x22a9a6, "Remote control", "Use the computer’s mouse and keyboard on this screen.", a),
    ];
    // (only while MeChat is the app for them: it has them, and MyAstra asks there)
    if b.may.iter().any(|x| x == "sms") { v.insert(3, thing(b, "sms", "chat-circle.fill", 0x2f97ff, "Text messages", "Read and write the SMS of this phone in MeChat on the computer.", a)); }
    page("MyAstra", Some(("Settings", back)), h, c.add(column().gap(8.0).align(Side::Fill).fill_w().add(head("On your computer")).add(group(d, v))).add(column().gap(8.0).align(Side::Fill).fill_w().add(head("On this phone")).add(group(d, vec![thing(b, "album", "laptop.fill", 0x3b82ec, "Photos from the computer", "The pictures on your computer appear in Photos on this phone. They come over Wi-Fi.", a)]))))
}

fn device(p: &Near, a: &mut Acts) -> View { let act = go(a, &format!("send {}", p.id)); column().gap(6.0).align(Side::Center).fill_w().key(("near", &p.id)).trans(Trans::Zoom).press(0.92).tap(act).add(pile().size(66.0, 66.0).round(33.0).bg(hex(if p.own { PINK } else { PLUM })).add(symbol(shape(&p.kind), 31.0).col(white(1.0)))).add(text(p.name.clone(), 13.0).weight(500).lines(2).col(Tone::Text).center()).add_if(p.own, || text(t("Your device"), 11.5).lines(1).col(Tone::Text2).center()) }
/// What there is to say about something on its way.
fn state(p: &Drop) -> String { match p.go.as_str() { "ring" => tf("Waiting for {}…", &p.who), "asked" if p.mine => tf("Waiting for {} to accept. Code: {}", &p.who).replacen("{}", &p.digits, 1), "moving" => format!("{}/s", size(p.rate)), "done" if p.mine => tf("Sent to {}", &p.who), "no" => t("Declined"), "stop" => t("Stopped"), "away" => t("The other device disconnected"), "bad" => t("The file could not be verified and was deleted"), _ => tf("From {}", &p.who) } }
fn over(p: &Drop) -> bool { !matches!(p.go.as_str(), "ring" | "asked" | "moving") }
fn moving(d: bool, p: &Drop, a: &mut Acts) -> View {
    let done = p.go == "done"; let (sym, c): (&str, Col) = if done { ("check-circle.fill", hex(0x32c75a).into()) } else if over(p) { ("x-circle.fill", Tone::Text2.into()) } else { (if p.mine { "arrow-circle-up.fill" } else { "arrow-circle-down.fill" }, hex(PINK).into()) };
    let end = if !over(p) { Some(("x.bold", format!("stop {}", p.x))) } else if done && p.open { Some((if p.what.is_empty() { "copy" } else { "arrow-square-out" }, format!("open {}", p.x))) } else { None };
    let r = row().gap(13.0).fill_w().min_h(60.0).pad4(15.0, 10.0, 12.0, 10.0).add(symbol(sym, 32.0).col(c)).add(column().gap(1.0).fill_w().add(text(if p.what.is_empty() { t("A text") } else { p.what.clone() }, 15.5).weight(600).lines(1).col(Tone::Text)).add(text(state(p), 13.0).lines(2).col(Tone::Text2))).kids(end.map(|(s, x)| pile().size(36.0, 36.0).round(18.0).bg(Tone::Field).press(0.88).tap(go(a, &x)).add(symbol(s, 17.0).col(Tone::Text))));
    column().align(Side::Fill).fill_w().round(26.0).bg(plate(d)).key(("drop", &p.x)).trans(Trans::Grow).add(r).add_if(p.go == "moving", || progress(Some(p.part.clamp(0.0, 1.0))).col(hex(PINK)).fill_w().pad4(15.0, 0.0, 15.0, 13.0))
}
pub fn petal(s: &Sys, h: f32, a: &mut Acts) -> View {
    let (d, b) = (s.dark, &s.beside); let back = a.on(Msg::Go("page".into(), "settings".into())); let mut c = column().gap(16.0).align(Side::Fill).fill_w().add(text(t(if b.held.is_empty() { "Tap a device to send files or text." } else { "Choose a device." }), 15.0).lead(1.35).col(Tone::Text2).pad2(4.0, 0.0));
    if !b.held.is_empty() { let away = go(a, "clear"); c = c.add(row().gap(13.0).fill_w().min_h(62.0).pad4(16.0, 0.0, 12.0, 0.0).round(26.0).bg(plate(d)).key("held").trans(Trans::Grow).add(symbol("files.fill", 30.0).col(hex(PINK))).add(text(b.held.clone(), 15.5).weight(600).lines(2).col(Tone::Text).fill_w()).add(pile().size(36.0, 36.0).round(18.0).bg(Tone::Field).press(0.88).tap(away).add(symbol("x.bold", 16.0).col(Tone::Text)))); }
    let all: Vec<View> = b.near.iter().map(|p| device(p, a)).collect(); let field = column().align(Side::Fill).fill_w().min_h(206.0).spread(Spread::Center).round(26.0).bg(plate(d)).pad2(14.0, 20.0);
    c = c.add(if all.is_empty() { field.add(column().gap(10.0).align(Side::Center).fill_w().key("none").add(symbol("flower-lotus.fill", 54.0).col(hex(PINK))).add(text(t("Looking for devices…"), 16.5).weight(600).col(Tone::Text).center()).add(text(tf("Open PetalDrop on another device on the same network, or visit {} in its browser.", "petal.astraos.it"), 13.5).lead(1.35).col(Tone::Text2).center().max_w(280.0))) } else { field.add(columns(3).gap(14.0).fill_w().kids(all)) });
    c = c.add(row().gap(10.0).fill_w().add(knob(d, "image.fill", "Photos", false, go(a, "pick photos"))).add(knob(d, "folder-open.fill", "Files", false, go(a, "pick files"))));
    if !b.drops.is_empty() { c = c.add(column().gap(8.0).align(Side::Fill).fill_w().add(head("Transfers")).kids(b.drops.iter().map(|p| moving(d, p, a)).collect::<Vec<_>>())); }
    let seen = a.on(Msg::Flip("petal")); c = c.add(column().gap(8.0).align(Side::Fill).fill_w().add(rows(d, 16.0, vec![row().gap(13.0).fill_w().min_h(52.0).pad4(16.0, 6.0, 14.0, 6.0).key("seen").add(text(t("Visible to nearby devices"), 16.0).weight(500).lines(2).col(Tone::Text).fill_w()).add(toggle(s.petal, seen))])).add(small(t("Devices on the same network can see this phone. Your own devices always can."))));
    page("PetalDrop", Some(("Settings", back)), h, c)
}
/// Somebody: the picture of their astraID, else the first letter of their name.
pub fn mug(name: &str, pic: &str, size: f32) -> View {
    let c = pile().size(size, size).round(size / 2.0); if !pic.is_empty() { return c.clip().add(cover(pic).size(size, size)).border(0.7, white(0.1)); }
    c.bg(hex(0x8e8e93)).add(match name.chars().next() { Some(l) => text(l.to_uppercase().to_string(), size * 0.46).weight(600).col(white(1.0)).center(), None => symbol("user.fill", size * 0.54).col(white(1.0)) })
}
/// Whose phone it is. (Signing in is the page of the first start: `Phone::sign_in`.)
pub fn astraid(s: &Sys, h: f32, sure: bool, a: &mut Acts) -> View {
    let d = s.dark; let back = a.on(Msg::Go("page".into(), "settings".into())); let pic = a.on(Msg::Go("me".into(), "pic".into())); let web = |a: &mut Acts, u: &str| a.on(Msg::Go("file".into(), format!("https://{u}")));
    let me = column().gap(4.0).align(Side::Center).fill_w().pad2(0.0, 6.0).add(pile().size(96.0, 96.0).key("mug").press(0.95).light().tap(pic).add(mug(&s.who, &s.pic, 96.0)).add(pile().size(30.0, 30.0).round(15.0).bg(plate(d)).at(1.0, 1.0).add(symbol("camera.fill", 15.0).col(Tone::Text2)))).add(space(6.0)).add(text(s.who.clone(), 23.0).weight(700).lines(1).col(Tone::Text).center()).add(text(s.mail.clone(), 14.5).lines(1).col(Tone::Text2).center());
    let (id, music) = (web(a, "id.astraos.it"), web(a, "music.astraos.it")); let apps = a.on(Msg::Go("page".into(), "x>enter".into())); let google = a.on(Msg::Go("page".into(), "x>google".into())); let out = a.on(Msg::Go("me".into(), if sure { "leave".into() } else { "sure".into() }));
    let c = column().gap(18.0).align(Side::Fill).fill_w().add(me).add(group(d, vec![line("device-mobile.fill", hex(0x8a8a94), "Name of this phone", &s.beside.name, 0), line("seal-check.fill", hex(0x32c75a), "Activation", &t(if s.active { "Active" } else { "Not active" }), 0)])).add(group(d, vec![line("user-gear.fill", hex(0x2f8bf0), "Manage your astraID", "", id), line("squares-four.fill", hex(0x9a4dff), "Apps with your astraID", "", apps), line("google-logo.bold", hex(0x4285f4), "Google account", "", google), line("music-notes.fill", hex(0xff2d6b), "Astra Music", "", music)]))
        .add(column().gap(8.0).align(Side::Fill).fill_w().add(pile().fill_w().h(52.0).round(26.0).bg(plate(d)).press(0.97).light().tap(out).key(("out", sure)).add(text(t(if sure { "Confirm sign out" } else { "Sign out" }), 16.5).weight(600).col(Tone::Alarm).center())).add_if(sure, || small(t("Contacts synced from your account are removed from this phone. They stay in your account."))));
    page("astraID", Some(("Settings", back)), h, c)
}

/// Somebody sends something: what it is, from whom, and the number that both devices show. The same sheet then says how far it is.
pub fn sheet(p: &Drop, a: &mut Acts) -> View { let out = a.on(Msg::Cancel); column().gap(0.0).align(Side::Fill).fill().add(pile().fill().tap(out)).add(comes(p, a).bg(hex(0x15151a)).round4([34.0, 34.0, 0.0, 0.0])) }
fn comes(p: &Drop, a: &mut Acts) -> View {
    let knob = |words: &str, strong: bool, act: u32| pile().fill_w().h(54.0).round(27.0).bg(if strong { Col::from(Tone::Bright) } else { white(0.13).into() }).press(0.97).light().tap(act).key(("drop", words)).add(text(t(words), 17.0).weight(600).col(white(1.0)).center()); let dim = |s: String| text(s, 14.5).lead(1.35).lines(3).col(white(0.64)).center();
    let sign: (&str, Color) = match p.go.as_str() { "done" => ("check.bold", hex(0x30c85a)), "away" | "bad" | "stop" => ("x.bold", hex(0x6e6e78)), _ => (shape(&p.kind), hex(PINK)) }; let disc = pile().size(84.0, 84.0).add_if(p.go == "moving", || ring(Some(p.part.clamp(0.0, 1.0)), 84.0).col(hex(PINK))).add(pile().size(68.0, 68.0).round(34.0).bg(sign.1).add(symbol(sign.0, 32.0).col(white(1.0)).key(("sign", sign.0)).trans(Trans::Zoom)));
    let what = if p.what.is_empty() { t("A text") } else { p.what.clone() }; let title = if p.go == "asked" { tf("{} wants to share with you", &p.who) } else { tf("From {}", &p.who) };
    let c = column().gap(8.0).align(Side::Center).fill_w().pad4(24.0, 28.0, 24.0, 40.0).add(disc).add(space(4.0)).add(text(title, 21.0).weight(700).lines(2).col(white(1.0)).center()).add(dim(what));
    match p.go.as_str() {
        "asked" => c.add(text(p.digits.clone(), 36.0).weight(600).col(white(1.0)).center()).add(dim(t("Check that the other device shows the same code."))).add(space(10.0)).add(row().gap(12.0).fill_w().add(knob("Decline", false, go(a, &format!("no {}", p.x)))).add(knob("Accept", true, go(a, &format!("yes {}", p.x))))),
        "done" => c.add_if(!p.text.is_empty(), || text(p.text.clone(), 16.0).lead(1.4).lines(8).col(white(0.92)).center()).add(space(10.0)).add_if(p.open, || knob(if p.what.is_empty() { "Copy" } else { "Open" }, true, go(a, &format!("open {}", p.x)))).add(knob("Done", false, a.on(Msg::Cancel))),
        "moving" => c.add(dim(format!("{}/s", size(p.rate)))).add(space(10.0)).add(knob("Stop", false, go(a, &format!("stop {}", p.x)))),
        _ => c.add(dim(state(p))).add(space(10.0)).add(knob("Close", false, a.on(Msg::Cancel))),
    }
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn sizes_as_people_say_them() { tongue::within("en", || { assert_eq!(size(900), "1 kB"); assert_eq!(size(12_345_678), "12.3 MB"); assert_eq!(size(2_500_000_000), "2.5 GB"); }); }
}
