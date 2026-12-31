//! What the language does, seen from outside: small programs and what they
//! come to.
use lyra::comp::{compile, Code};
use lyra::vm::{Lib, Vm, A, V};
use std::rc::Rc;

fn run(src: &str) -> String { run_in(&[], src) }
fn run_in(words: &[(&str, &str)], src: &str) -> String {
    let mut lib = Lib::default(); lyra::kit::put(&mut lib); lyra::view::lib(&mut lib); let mut code = Code::default(); let pre = compile(&mut code, &lib, &[("prelude".into(), lyra::kit::PRELUDE.into())]).unwrap_or_else(|e| panic!("{e:?}"));
    let mut vm = Vm { code, lib: Rc::new(lib), globals: vec![], dirty: true, place: Default::default(), words: words.iter().map(|w| (w.0.to_string(), w.1.to_string())).collect(), acts: vec![], ready: vec![], host: Default::default(), written: Default::default(), waited: Default::default() }; vm.globals.resize(vm.code.globals.len(), V::None); for k in &pre.start { let f = vm.clo(*k); assert!(vm.now(&f, A::default()).is_ok()); }
    let mut lib = Rc::try_unwrap(std::mem::take(&mut vm.lib)).ok().unwrap(); for (n, i) in &pre.names { let v = vm.globals[*i as usize].clone(); if let Some(k) = n.strip_prefix("list_") { lib.ext.insert(("list", k.into()), v); } else if let Some(k) = n.strip_prefix("map_") { lib.ext.insert(("map", k.into()), v); } }
    let p = match compile(&mut vm.code, &lib, &[("t.lyra".into(), src.into())]) { Ok(p) => p, Err(e) => return format!("fault {}:{}: {}", e[0].line, e[0].col, e[0].what) }; vm.lib = Rc::new(lib); vm.globals.resize(vm.code.globals.len(), V::None);
    for k in &p.start { let f = vm.clo(*k); if let Err(e) = vm.now(&f, A::default()) { return format!("error {}: {}", vm.place.1.line, e.text()); } } vm.globals[p.names["r"] as usize].text()
}
/// In another language what is shown changes, and what the program works with does not.
#[test] fn other_languages() {
    let it = [("now", "ora"), ("wrong", "sbagliata"), ("Music", "Musica"), ("It is {}", "È {}")];
    assert_eq!(run_in(&it, "let r = \"that is wrong\".has(\"wrong\")"), "true"); assert_eq!(run_in(&it, "var l = []\nl.add(\"now\")\nlet r = l[0] == \"now\""), "true"); assert_eq!(run_in(&it, "func f(a) { return a + \"!\" }\nlet r = f(\"now\")"), "ora!"); assert_eq!(run_in(&it, "let r = t(\"It is {}\", 5)"), "È 5");
}
/// What an app asks about itself is an answer, not a function (which would always be true).
#[test] fn what_the_app_is() { assert_eq!(run("let r = app.phone ? 1 : 2"), "2"); assert_eq!(run("let r = app.phone() ? 1 : 2"), "2"); assert_eq!(run("let r = app.system == app.system()"), "true"); }
#[test] fn sums() { assert_eq!(run("let r = 1 + 2 * 3 - 4 / 2"), "5"); assert_eq!(run("let r = 7 % 3 + 2"), "3"); assert_eq!(run("let r = 0.1 + 0.2"), "0.3"); assert_eq!(run("let r = -5 % 3"), "1"); }
#[test] fn texts() { assert_eq!(run("let n = 3\nlet r = \"a \\(n + 1) b\""), "a 4 b"); assert_eq!(run("let r = \"Ciao\".upper() + \"x\".repeat(2)"), "CIAOxx"); assert_eq!(run("let r = \"a,b,c\".split(\",\").count"), "3"); assert_eq!(run("let r = \"/a/b/photo.JPG\".ext() + \"/a/b.c\".name()"), "jpgb.c"); }
#[test] fn lists() { assert_eq!(run("let r = [3, 1, 2].sorted().map { it * 2 }"), "[2, 4, 6]"); assert_eq!(run("let r = [1, 2, 3, 4].filter { n in n % 2 == 0 }.join(\"-\")"), "2-4"); assert_eq!(run("let r = [[a: 2], [a: 1]].sorted(by: \"a\").map { it.a }"), "[1, 2]"); assert_eq!(run("var l = [1]\nl.add(2)\nlet r = l[-1]"), "2"); assert_eq!(run("let r = [5, 6].reduce(0) { a, b in a + b }"), "11"); }
#[test] fn ways() { assert_eq!(run("func f(n) { if n < 2 { return n }; return f(n - 1) + f(n - 2) }\nlet r = f(15)"), "610"); assert_eq!(run("var r = 0\nfor i in 1..=4 { if i == 3 { continue }; r += i }"), "7"); assert_eq!(run("var r = \"\"\nfor k, v in [a: 1, b: 2] { r += k + v }"), "a1b2"); assert_eq!(run("var r = 0\nwhile true { r += 1; if r > 4 { break } }"), "5"); }
#[test] fn choices() { assert_eq!(run("func f(x) { match x { 1, 2 { return \"low\" } 3..=9 { return \"mid\" } else { return \"high\" } } }\nlet r = f(2) + f(5) + f(50)"), "lowmidhigh"); assert_eq!(run("let a = none\nlet r = a ?? 4"), "4"); assert_eq!(run("let a = none\nlet r = a?.b ?? \"no\""), "no"); assert_eq!(run("let r = 3 > 2 ? \"yes\" : \"no\""), "yes"); }
#[test] fn things() { assert_eq!(run("struct P { x = 1\n y = 2\n func sum() { return self.x + self.y } }\nlet p = P(x: 5)\np.y = 10\nlet r = p.sum()"), "15"); assert_eq!(run("struct P { x = 1 }\nlet r = P().z"), "error 2: a P has no “z”"); }
#[test] fn caught() { assert_eq!(run("func make() { var n = 0; return { n += 1; n } }\nlet a = make()\na()\nlet r = a()"), "2"); assert_eq!(run("var l = []\nfor i in 0..3 { l.add({ i }) }\nlet r = l.map { it() }"), "[0, 1, 2]"); }
#[test] fn wrong() { assert_eq!(run("var r = 0\ntry { throw \"oh\" } catch e { r = e }"), "oh"); assert_eq!(run("let r = try [1].oops() + 1 ?? 9"), "9"); assert_eq!(run("let r = foo"), "fault 1:9: nobody knows “foo”"); assert_eq!(run("let r = [1].hug()"), "error 1: a list has no “hug”"); }
#[test] fn bindings() { assert_eq!(run("var a = [n: 1]\nfunc set(b) { b.value = 7 }\nset($a.n)\nlet r = a.n"), "7"); }
#[test] fn quick() { let t = std::time::Instant::now(); assert_eq!(run("var r = 0\nfor i in 0..1000000 { r += i % 7 }"), "2999997"); eprintln!("a million rounds: {:?}", t.elapsed()); }

/// What the Calculator (and the Converter in it) makes of a line; what is not a
/// number is refused, and not taken for 0.
#[test]
fn the_calculator_reckons() {
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../apps/calculator/src/reckon.lyra")).unwrap();
    for (line, r) in [("1+2×3", "7"), ("5.", "5"), (".5+1", "1.5"), ("5.+1", "6"), ("200+10%", "220"), ("2(3+4)", "14"), ("−(2−5)", "3"), ("2^10", "1024"), ("5!", "120"), ("√9", "3"), ("sin(90)", "1"), ("0", "0"),
        ("1.2.3", "none"), ("1.000.5", "none"), (".", "none"), ("2+", "none"), ("abc", "none"), ("", "none")] {
        assert_eq!(run(&format!("var degrees = true\n{src}\nlet v = reckon(\"{line}\")\nlet r = v == none ? \"none\" : v")), r, "{line}");
    }
}
/// What an app has not asked for, it may not do.
#[test]
fn an_app_stays_in_its_place() {
    let h = std::env::temp_dir().join(format!("astra-place-{}", std::process::id())); let d = h.join("home/.local/share/astra/apps/x"); std::fs::create_dir_all(&d).unwrap(); std::fs::create_dir_all(h.join("home/.ssh")).unwrap(); std::fs::write(h.join("home/a.txt"), "a").unwrap(); std::fs::write(h.join("home/.ssh/key"), "k").unwrap(); std::fs::write(d.join("own"), "o").unwrap(); std::env::set_var("HOME", h.join("home"));
    let reach = |allow: &[&str], ours: bool, p: &str| lyra::kit::allowed(&d, allow, ours, p);
    assert!(reach(&[], false, "app:own")); assert!(!reach(&[], false, "~/a.txt")); assert!(!reach(&[], false, "app:../../../../../a.txt")); assert!(!reach(&[], false, "app:../y/store.json"));
    assert!(reach(&["files"], false, "~/a.txt")); assert!(!reach(&["files"], false, "~/.ssh/key")); assert!(!reach(&["files"], false, "~/x/../.ssh/key")); assert!(!reach(&["system"], false, "~/a.txt")); assert!(reach(&["system"], true, "~/.ssh/key"));
    std::os::unix::fs::symlink(h.join("home/.ssh"), h.join("home/door")).unwrap(); assert!(!reach(&["files"], false, "~/door/key")); std::fs::remove_dir_all(&h).unwrap();
}
/// Whoever looks for a name of the library finds it in the reference.
#[test]
fn every_name_is_told() {
    let r = lyra::words(); let have: std::collections::HashSet<&str> = r.iter().map(|w| w.name.as_str()).collect(); let inner = ["code.", "chess.", "post.", "system.", "_", "table", "separator"];
    let miss: Vec<String> = lyra::run::names().into_iter().filter(|n| !have.contains(n.as_str()) && !inner.iter().any(|i| n.starts_with(i))).collect(); assert!(miss.is_empty(), "not in words.txt: {miss:?}");
}
/// And what the reference tells is there.
#[test]
fn nothing_is_promised() {
    let have: std::collections::HashSet<String> = lyra::run::names().into_iter().collect(); let inner = include_str!("../src/pick.lyra").to_string() + include_str!("../src/play.lyra");
    let miss: Vec<String> = lyra::words().into_iter().filter(|w| w.part != "The language" && w.form.contains('(') && !w.name.starts_with('.') && !have.contains(&w.name) && !inner.contains(&format!("func {}(", w.name.replace('.', "_"))) && !inner.contains(&format!("struct {} ", w.name))).map(|w| w.name).collect(); assert!(miss.is_empty(), "in words.txt, but not in the library: {miss:?}");
}
/// The looks and the happenings of the reference are known to the views.
#[test]
fn looks_are_there() {
    let src = include_str!("../src/view.rs"); let miss: Vec<String> = lyra::words().into_iter().filter(|w| ["How it looks", "What happens"].contains(&w.part.as_str()) && w.name.starts_with('.') && !src.contains(&format!("\"{}\"", &w.name[1..]))).map(|w| w.name).collect(); assert!(miss.is_empty(), "in words.txt, but no part has it: {miss:?}");
}

/// Nothing waits while a window is drawn, and no function hides a word of the
/// language: small examples, and all the apps of the system.
#[test]
fn windows_are_drawn_at_once() {
    let see = |s: &str| { let f = [("m.lyra".to_string(), s.to_string())]; let mut v = lyra::lint::doubled(&f); v.extend(lyra::lint::drawn(&f)); v.iter().map(|f| f.line).collect::<Vec<_>>() };
    assert_eq!(see("func a() { return files.read(\"x\") }\nwindow \"W\" {\n text(a())\n button(\"B\") { a() }\n}"), [1]); assert_eq!(see("window \"W\" {\n button(\"B\") { alert(\"x\") }\n column { row { text(files.read(\"x\")) } }\n}"), [3]);
    assert_eq!(see("window \"W\" {\n let l = [1].map { sleep(1) }\n spawn { sleep(1) }\n}"), [2]); assert_eq!(see("func check(p) { return p }\nwindow \"W\" { text(\"a\") }"), [1]); assert_eq!(lyra::lint::unknown(&[("m.lyra".into(), "on start { files.lsit(\"x\"); files.list(\"x\") }".into())]).len(), 1); assert!(see("state s = \"\"\non start { s = files.read(\"x\") }\nwindow \"W\" { text(s) }").is_empty());
    let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps"); let mut bad = vec![]; let mut n = 0; for a in std::fs::read_dir(&d).unwrap().flatten().filter(|a| a.path().is_dir()) { let (f, m) = lyra::run::Files::open(&a.path()).unwrap(); if !m.run.is_empty() { continue; } let c = f.code(); n += 1; for x in lyra::lint::doubled(&c).into_iter().chain(lyra::lint::drawn(&c)).chain(lyra::lint::unknown(&c)) { bad.push(format!("{}: {x}", m.id)); } } assert!(n > 20); assert!(bad.is_empty(), "{}", bad.join("\n"));
}
/// Every word for texts, lists, tables, numbers and time does what the reference says.
#[test]
fn words_do_what_they_say() {
    let t: &[(&str, &str)] = &[
        ("\"abc\".count", "3"), ("\"Ab\".upper()", "AB"), ("\"Ab\".lower()", "ab"), ("\"ab c\".cap()", "Ab c"), ("\" a \".trim() + \"|\"", "a|"), ("\"a,b\".split(\",\")", "[\"a\", \"b\"]"), ("\"a  b\".words().count", "2"), ("\"abc\".letters().join(\"-\")", "a-b-c"),
        ("\"aba\".replace(\"a\", \"x\")", "xbx"), ("\"abcdef\".slice(1, 3)", "bc"), ("\"abc\".has(\"bc\")", "true"), ("\"abc\".starts(\"ab\")", "true"), ("\"abc\".ends(\"bc\")", "true"), ("\"Perché\".like(\"PERCHE\")", "true"), ("\"a=b=c\".before(\"=\")", "a"), ("\"a=b=c\".after(\"=\")", "b=c"), ("\"a=b=c\".beforeLast(\"=\")", "a=b"), ("\"a=b=c\".afterLast(\"=\")", "c"),
        ("\"abcb\".index(\"b\")", "1"), ("\"abcb\".lastIndex(\"b\")", "3"), ("\"abc\".index(\"x\") == none", "true"), ("\"ab\".repeat(2)", "abab"), ("\"7\".pad(3, \"0\")", "007"), ("\"2.5\".number() + 1", "3.5"), ("\"x\".number() == none", "true"), ("\"a b&\".url()", "a%20b%26"), ("\"a%20b\".unurl()", "a b"), ("\"abc\".base64()", "YWJj"), ("\"{\\\"a\\\": 4}\".json().a", "4"), ("\"a\".code()", "97"),
        ("\"/a/b.txt\".name", "b.txt"), ("\"/a/b.txt\".folder", "/a"), ("\"/a/b.TXT\".ext", "txt"), ("\"/a/b.txt\".stem", "b"),
        ("[1].add(2)", "[1, 2]"), ("[1, 2].insert(1, 9)", "[1, 9, 2]"), ("[1, 2].insert(9, at: 0)", "[9, 1, 2]"), ("[1].addAll([2, 3])", "[1, 2, 3]"), ("[1, 2, 1].remove(1)", "true"), ("[4, 5, 6].removeAt(1)", "5"), ("[1, 2, 3].removeWhere({ it > 1 })", "?"), ("[1, 2].pop()", "2"), ("[1, 2].shift()", "1"), ("[1, 2].clear()", "[]"), ("[1, 2, 3].swap(0, 2)", "[3, 2, 1]"),
        ("[4, 5].first", "4"), ("[4, 5].last", "5"), ("[].empty", "true"), ("[1, 2].map({ it + 1 })", "[2, 3]"), ("[1, 2].flatMap({ [it, it] })", "[1, 1, 2, 2]"), ("[1, 2].filter({ it > 1 })", "[2]"), ("[1, 2].find({ it > 1 })", "2"), ("[1, 2].findIndex({ it > 1 })", "1"), ("[1, 2].findIndex({ it > 7 }) == none", "true"), ("[1, 2].all({ it > 0 })", "true"), ("[1, 2].some({ it > 1 })", "true"), ("[1, 2].any({ it > 2 })", "false"), ("[1, 2].each({ x, i in x })", "?"), ("[1, 2, 3].tally({ it > 1 })", "2"), ("[[n: 1], [n: 2]].total({ it.n })", "3"), ("[1, 2].reduce(1) { a, b in a + b }", "4"),
        ("[3, 1, 2].sortBy({ it })", "[1, 2, 3]"), ("[3, 1].sorted()", "[1, 3]"), ("[1, 3, 2].sorted({ -it })", "[3, 2, 1]"), ("[1, 2, 3].group({ it % 2 }).keys().count", "2"), ("[1, 1, 2].unique()", "[1, 2]"), ("[1, 2, 3].shuffled().sorted()", "[1, 2, 3]"), ("[1, 2].reversed()", "[2, 1]"), ("[7].random()", "7"), ("[1, 2, 3].chunks(2)", "[[1, 2], [3]]"), ("[1, 2, 3].take(2)", "[1, 2]"), ("[1, 2, 3].drop(2)", "[3]"), ("[1, 2].join(\"+\")", "1+2"), ("[1, 2].sum()", "3"), ("[1, 5, 2].max()", "5"), ("[4, 1].min()", "1"),
        ("[a: 1, b: 2].keys()", "[\"a\", \"b\"]"), ("[a: 1, b: 2].values()", "[1, 2]"), ("[a: 1].get(\"b\", 5)", "5"), ("[a: 1].merge([b: 2]).b", "2"), ("3.within(1..5)", "true"), ("7.within(1..5)", "false"), ("#ff0000.fade(0.5) == none", "false"),
        ("date(time(2026, 12, 26, 5, 30)).day", "26"), ("date(time(2026, 12, 26, 5, 30)).minute", "30"), ("date(time(2026, 12, 26, 5, 30)).weekday", "5"), ("dayName(0)", "Monday"), ("monthName(1)", "January"), ("monthDays(2024, 2)", "29"), ("monthDays(2026, 12)", "31"), ("when(time(2026, 12, 26, 5, 30), as: \"d MMMM\")", "26 December"),
        ("round(2.5)", "3"), ("round(2.46, to: 1)", "2.5"), ("floor(-1.5)", "-2"), ("ceil(1.2)", "2"), ("abs(-3)", "3"), ("min(3, 1, 2)", "1"), ("max(3, 1)", "3"), ("sqrt(9)", "3"), ("pow(2, 5)", "32"), ("log2(8)", "3"), ("log10(1000)", "3"), ("num(\"4\")", "4"), ("str(4) + \"!\"", "4!"), ("kind([1])", "list"), ("kind(\"a\")", "text"), ("kind(1)", "number"), ("json([a: 1])", "?"), ("uuid() == uuid()", "false"), ("random(3, 3)", "3"),
    ];
    let bad: Vec<String> = t.iter().filter_map(|(e, w)| { let r = run(&format!("let r = {e}")); (if *w == "?" { r.starts_with("fault") || r.starts_with("error") } else { r != *w }).then(|| format!("{e}: {r}, not {w}")) }).collect(); assert!(bad.is_empty(), "{}", bad.join("\n"));
    let miss: Vec<String> = lyra::words().into_iter().filter(|w| (w.part == "Words" || w.part == "Lists and tables") && !t.iter().any(|(e, _)| e.contains(&w.name))).map(|w| w.name).collect(); assert!(miss.is_empty(), "nobody tried {miss:?}");
}
/// Every word for how a view looks and what happens to it is known.
#[test]
fn views_know_their_words() {
    let bad: Vec<String> = lyra::words().into_iter().filter(|w| (w.part == "How it looks" || w.part == "What happens") && w.name.starts_with('.')).filter_map(|w| { let on = if [".fit", ".cover", ".stretch"].contains(&w.name.as_str()) { "image" } else { "text" }; let r = run(&format!("let r = kind({on}(\"a\"){}(1) {{ }})", w.name)); r.contains(&w.name[1..]).then(|| format!("{}: {r}", w.name)) }).collect(); assert!(bad.is_empty(), "{}", bad.join("\n"));
}
/// A file goes over another only when that is asked for, and never over a folder.
#[test] fn files_that_replace() {
    use lyra::kit::put_at; let d = std::env::temp_dir().join(format!("astra-move-{}", std::process::id())); std::fs::create_dir_all(d.join("dir")).unwrap(); let (new, old) = (d.join("new"), d.join("old")); std::fs::write(&new, "2").unwrap(); std::fs::write(&old, "1").unwrap();
    assert!(put_at(&new, &old, false).is_err()); assert_eq!(std::fs::read(&old).unwrap(), b"1"); assert!(put_at(&new, &d.join("dir"), true).is_err()); assert!(put_at(&new, &old, true).is_ok()); assert_eq!(std::fs::read(&old).unwrap(), b"2"); assert!(!new.exists()); assert!(put_at(&d.join("dir"), &d.join("dir/in"), false).is_err()); let _ = std::fs::remove_dir_all(&d);
}
