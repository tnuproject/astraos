//! What a conversation needs: a field that grows, a list that keeps its place, a sign when something is seen.
use ui::*;

fn acts(u: &mut Ui) -> Vec<(u32, Val)> { u.out.drain(..).filter_map(|o| if let Out::Event(e) = o { Some((e.act, e.val)) } else { None }).collect() }
fn letter(c: &str) -> Key { Key { name: c.into(), text: c.into(), ..Default::default() } }
fn field(v: &str) -> View { View::new(Kind::Editor { v: v.into(), lang: String::new(), act: 1, size: 14.0, numbers: false, mono: false, go: 0, marks: vec![], names: vec![], grow: 4, done: 2, hint: "Message".into(), ink: None }).fill_w().key("field") }
fn room(v: &str) -> View { column().align(Side::Fill).fill().add(gap()).add(field(v)) }
fn high(u: &Ui, k: &str) -> f32 { u.rect_of(gap().key(k).m.key).unwrap().h }

#[test]
fn a_message_grows() {
    let mut u = Ui::new(300.0, 400.0, Theme::default()); u.set(room("")); u.resize(300.0, 400.0, false); u.focus_key(gap().key("field").m.key); let one = high(&u, "field"); assert!((18.0..22.0).contains(&one), "{one}");
    assert!(u.key(&letter("a"))); assert_eq!(acts(&mut u), [(1, Val::Str("a".into()))]); assert_eq!(high(&u, "field"), one);
    assert!(u.key(&Key { shift: true, ..Key::plain("enter") })); assert_eq!(acts(&mut u), [(1, Val::Str("a\n".into()))]); assert_eq!(high(&u, "field"), one * 2.0);
    for _ in 0..9 { u.key(&Key { shift: true, ..Key::plain("enter") }); } assert_eq!(high(&u, "field"), one * 4.0); u.out.clear();
    assert!(u.key(&Key::plain("enter"))); assert_eq!(acts(&mut u), [(2, Val::Str(format!("a{}", "\n".repeat(10))))]);
    // it is sent, and the field is empty again
    u.set(room("")); assert_eq!(high(&u, "field"), one); u.paste("one two"); assert_eq!(acts(&mut u), [(1, Val::Str("one two".into()))]);
    // the app puts something in, and one goes on writing behind it
    u.set(room("one two")); u.set(room("one two three")); u.key(&letter("!")); assert_eq!(acts(&mut u), [(1, Val::Str("one two three!".into()))]);
    // long words need more lines too
    u.set(room(&"many words ".repeat(12))); assert!(high(&u, "field") > one * 2.5);
}
#[test]
fn the_app_can_have_some_keys() {
    let mut u = Ui::new(300.0, 400.0, Theme::default()); let v = |on: bool| { let v = room("@a"); if on { v.on_key("up", 7).on_key("enter", 8) } else { v } };
    u.set(v(true)); u.resize(300.0, 400.0, false); u.focus_key(gap().key("field").m.key); u.key(&Key::plain("up")); u.key(&Key::plain("enter")); assert_eq!(acts(&mut u), [(7, Val::None), (8, Val::None)]);
    u.set(v(false)); u.key(&Key::plain("enter")); assert_eq!(acts(&mut u), [(2, Val::Str("@a".into()))]);
}

fn list(from: i32, to: i32) -> View { let rows = (from..to).map(|i| gap().h(50.0).key(i)); let k = column().align(Side::Fill).fill_w().add({ let mut g = gap().h(30.0).key("more"); g.m.show = 9; g }).kids(rows); View::new(Kind::Scroll { across: false, bar: true, end: true, to: 0, tells: 0 }).add(k).fill() }
fn at(u: &Ui, k: i32) -> f32 { fn f(n: &node::Node, k: u64) -> Option<u32> { if n.m.key == k { return Some(n.id); } n.kids.iter().find_map(|c| f(c, k)) } let r = u.root.as_ref().unwrap(); r.where_is(f(r, gap().key(k).m.key).unwrap()).unwrap().y }
fn rest(u: &mut Ui) { for _ in 0..200 { u.tick(1.0 / 60.0); } }

#[test]
fn a_list_keeps_its_place() {
    let mut rec = gfx::Rec::new(300, 400, 1.0); let mut u = Ui::new(300.0, 400.0, Theme::default()); u.set(list(100, 130)); u.resize(300.0, 400.0, false); u.draw(&mut rec, None); rest(&mut u); assert_eq!(at(&u, 129), 350.0, "it begins at its end"); assert!(acts(&mut u).is_empty());
    // something new at the end is followed
    u.set(list(100, 131)); rest(&mut u); assert_eq!(at(&u, 130), 350.0);
    // two at once, while it still moves
    u.set(list(100, 132)); u.tick(1.0 / 60.0); u.set(list(100, 133)); rest(&mut u); assert_eq!(at(&u, 132), 350.0);
    // further up: what is read stays, whatever comes at the end or above
    u.wheel(100.0, 100.0, 0.0, -600.0, true); rest(&mut u); let y = at(&u, 118); u.set(list(100, 140)); assert_eq!(at(&u, 118), y); rest(&mut u); assert_eq!(at(&u, 118), y);
    u.set(list(60, 140)); assert_eq!(at(&u, 118), y); rest(&mut u); assert_eq!(at(&u, 118), y); assert!(acts(&mut u).is_empty());
    // the upper end comes into sight, and says so once
    u.wheel(100.0, 100.0, 0.0, -9000.0, true); rest(&mut u); assert_eq!(acts(&mut u), [(9, Val::None)]); let y = at(&u, 60); u.set(list(30, 140)); assert_eq!(at(&u, 60), y); rest(&mut u); assert!(acts(&mut u).is_empty()); u.wheel(100.0, 100.0, 0.0, -9000.0, true); rest(&mut u); assert_eq!(acts(&mut u), [(9, Val::None)]);
}
#[test]
fn a_word_that_leads_somewhere() {
    let mut v = text("see https://astraos.it now", 14.0); if let Kind::Text(t) = &mut v.kind { t.links = vec![(4, 22, "https://astraos.it".into())]; } v.m.tap = 5; let mut u = Ui::new(400.0, 40.0, Theme::default()); u.set(row().add(v)); u.resize(400.0, 40.0, false);
    u.down(80.0, 10.0, 0, false); u.up(80.0, 10.0); assert_eq!(acts(&mut u), [(5, Val::Str("https://astraos.it".into()))]); u.down(8.0, 10.0, 0, false); u.up(8.0, 10.0); assert!(acts(&mut u).is_empty());
    // beside the word, what the words stand in is pressed
    let mut v = text("see https://astraos.it now", 14.0); if let Kind::Text(t) = &mut v.kind { t.links = vec![(4, 22, "https://astraos.it".into())]; } v.m.tap = 5; let mut b = row().add(v); b.m.tap = 7; u.set(b); u.resize(400.0, 40.0, false);
    u.down(8.0, 10.0, 0, false); u.up(8.0, 10.0); assert!(matches!(acts(&mut u)[..], [(7, Val::Pt(..))])); u.down(80.0, 10.0, 0, false); u.up(80.0, 10.0); assert_eq!(acts(&mut u), [(5, Val::Str("https://astraos.it".into()))]);
}
#[test]
fn a_list_goes_where_it_is_told() {
    let to = |k: i32, end: i32| { let mut v = list(100, end); if let Kind::Scroll { to, tells, .. } = &mut v.kind { *to = if k > 0 { gap().key(k).m.key } else { 0 }; *tells = 4; } v };
    let mut rec = gfx::Rec::new(300, 400, 1.0); let mut u = Ui::new(300.0, 400.0, Theme::default()); u.set(to(110, 140)); u.resize(300.0, 400.0, false); u.draw(&mut rec, None); rest(&mut u); assert_eq!(at(&u, 110), 175.0, "it begins at the one that was asked for"); assert_eq!(acts(&mut u), [(4, Val::Bool(false))]);
    u.set(to(139, 140)); rest(&mut u); assert_eq!(at(&u, 139), 350.0); assert_eq!(acts(&mut u), [(4, Val::Bool(true))]);
    // from the end to somewhere above
    u.set(to(112, 140)); rest(&mut u); assert_eq!(at(&u, 112), 175.0); assert_eq!(acts(&mut u), [(4, Val::Bool(false))]);
}
#[test]
fn the_caret_goes_along() {
    let mut u = Ui::new(300.0, 400.0, Theme::default()); u.set(room("")); u.resize(300.0, 400.0, false); u.focus_key(gap().key("field").m.key); let at = |u: &mut Ui| { fn f(n: &mut node::Node) -> Option<usize> { if let node::Ex::Edit(e) = &n.ex { return Some(e.at); } n.kids.iter_mut().find_map(f) } f(u.root.as_mut().unwrap()).unwrap() };
    let mut s = String::new(); for c in "Hello there, look".chars() { u.key(&letter(&c.to_string())); let was = s.clone(); s.push(c); u.set(room(&was)); assert_eq!(at(&mut u), s.len(), "{s}"); u.tick(1.0 / 60.0); }
    u.set(room(&s)); assert_eq!(at(&mut u), s.len());
}
/// The window changes for another reason while somebody writes: the numbers of
/// its actions move, and the words in it are those from before the last letters.
#[test]
fn letters_are_not_lost() {
    fn act(mut v: View, n: u32) -> View { match &mut v.kind { Kind::Editor { act, .. } | Kind::Field { act, .. } => *act = n, _ => {} } v.kids = v.kids.into_iter().map(|k| act(k, n)).collect(); v }
    for one_line in [false, true] {
        let v = |s: &str, n: u32| { let v = if one_line { column().fill().add(ui::field(s, "", 1).key("field")) } else { room(s) }; act(v, n) };
        let mut u = Ui::new(300.0, 400.0, Theme::default()); u.set(v("", 1)); u.resize(300.0, 400.0, false); u.focus_key(gap().key("field").m.key);
        u.key(&letter("m")); u.key(&letter("o")); u.set(v("mo", 1)); u.key(&letter("u")); u.set(v("mo", 5)); u.key(&letter("n")); u.set(v("mou", 5)); u.set(v("mou", 6)); u.key(&letter("t"));
        assert_eq!(acts(&mut u).pop(), Some((6, Val::Str("mount".into())))); u.set(v("mount", 6));
        // what the app puts in is there all the same
        u.set(v("", 7)); u.key(&letter("a")); assert_eq!(acts(&mut u).pop(), Some((7, Val::Str("a".into()))));
    }
}
/// A search appears above the field one was writing in: one writes in the search, also if the field below was made anew.
#[test]
fn what_appears_is_written_in() {
    let v = |search: bool| { let mut v = column().align(Side::Fill).fill(); if search { v = v.add(row().add(row().add(gap().w(9.0)).add(ui::field("", "Search", 5)).focus()).add(gap())); } v.add(row().add(row().add(field("").focus())).add(gap())) };
    let mut u = Ui::new(300.0, 400.0, Theme::default()); u.set(v(false)); u.resize(300.0, 400.0, false); u.key(&letter("a")); assert_eq!(acts(&mut u), [(1, Val::Str("a".into()))]);
    u.set(v(true)); u.key(&letter("b")); assert_eq!(acts(&mut u), [(5, Val::Str("b".into()))]);
    u.set(v(false)); u.key(&letter("c")); assert_eq!(acts(&mut u).pop().map(|a| a.0), Some(1));
}
