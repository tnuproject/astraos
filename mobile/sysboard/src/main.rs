//! The phone without a phone: a script presses and pulls, and pictures come out. For tests, and to look at.
//!     sysboard-phone [--size 1440x3120] [--scale 3.75] [--lang it] [--light] [--out DIR] [--script FILE]
//! In a script: wait S · tap X Y · hold X Y S · drag X Y X Y S · from X Y / to X Y S / off · type WORDS · key NAME · press power|up|down S · open ID · light · dark · unlock · shot NAME · film NAME FPS S · speed
use gfx::{Image, Rec, Renderer};
use std::{path::PathBuf, sync::Arc, time::Instant};
use sysboard::{host::Demo, Button, Phone, Touch};

struct Run { p: Phone, out: PathBuf, r: Renderer, img: Arc<Image>, film: Option<(String, f32, f32, u32)>, at: [f32; 2], took: Vec<f32> }
impl Run {
    fn draw(&mut self) { let mut c = Rec::new(self.img.w, self.img.h, self.p.scale); let t = Instant::now(); self.p.draw(&mut c); if self.p.pop.on() { self.p.strip(&mut c, true); } self.r.draw(&c.list, &self.img, &[], true); self.took.push(t.elapsed().as_secs_f32() * 1000.0); }
    fn shot(&mut self, n: &str) { self.draw(); let f = self.out.join(format!("{n}.png")); std::fs::write(&f, self.img.png()).unwrap(); println!("{}", f.display()); }
    fn pass(&mut self, s: f32) { let mut left = s; while left > 0.0 { let dt = left.min(1.0 / 120.0); self.p.tick(dt); left -= dt; if let Some((n, every, next, i)) = &mut self.film { *next -= dt; if *next <= 0.0 { *next += *every; let n = format!("{n}-{:04}", *i); *i += 1; self.shot(&n); } } } }
    fn go(&mut self, x: f32, y: f32, s: f32) { let n = (s * 120.0).ceil().max(1.0) as usize; let [a, b] = self.at; for i in 1..=n { let k = i as f32 / n as f32; self.p.touch(Touch::Move, a + (x - a) * k, b + (y - b) * k); self.pass(s / n as f32); } self.at = [x, y]; }
    /// What the Market asks for comes from a server that runs here.
    fn serve(&mut self, base: &str) {
        let get = |u: &str| std::process::Command::new("curl").args(["-sS", "-m", "30", &format!("{base}{u}")]).output().ok().map(|o| o.stdout).unwrap_or_default(); self.p.tick(0.01);
        let l: Vec<String> = self.p.host.log(); for x in l { let Some(x) = x.strip_prefix("shop ") else { continue }; if let Some(p) = x.strip_prefix("ask ") { let v: serde_json::Value = serde_json::from_slice(&get(p)).unwrap_or_default(); self.p.shop.tell("said", &serde_json::json!([p, if v["error"].is_null() { v } else { serde_json::Value::Null }])); } else if let Some(n) = x.strip_prefix("pic ") { if let Some(i) = Image::decode(&get(n.split_once(':').map_or("", |x| x.1))) { gfx::assets::put(n, i); self.p.shop.drawn(n); } else { println!("no picture: {n}"); } } else { println!("{x}"); } } self.p.renew();
    }
    fn line(&mut self, l: &str) {
        let w: Vec<&str> = l.split_whitespace().collect(); let n = |i: usize| w.get(i).and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
        match w.first().copied().unwrap_or("#") {
            "#" => {} "wait" => self.pass(n(1)), "tap" => { self.p.touch(Touch::Down, n(1), n(2)); self.pass(0.05); self.p.touch(Touch::Up, n(1), n(2)); self.pass(0.01); }
            "hold" => { self.p.touch(Touch::Down, n(1), n(2)); self.pass(n(3)); self.p.touch(Touch::Up, n(1), n(2)); } "drag" => { self.at = [n(1), n(2)]; self.p.touch(Touch::Down, n(1), n(2)); self.go(n(3), n(4), n(5).max(0.02)); self.p.touch(Touch::Up, n(3), n(4)); }
            "from" => { self.at = [n(1), n(2)]; self.p.touch(Touch::Down, n(1), n(2)); } "to" => self.go(n(1), n(2), n(3).max(0.01)), "off" => { let [x, y] = self.at; self.p.touch(Touch::Up, x, y); }
            "type" => for c in l[5..].chars() { self.p.key(&ui::Key { name: c.to_string(), text: c.to_string(), ..Default::default() }); self.pass(0.03); }, "key" => self.p.key(&ui::Key::plain(w[1])),
            "press" => { let b = match w[1] { "up" => Button::Up, "down" => Button::Down, _ => Button::Power }; self.p.button(b, true); self.pass(n(2).max(0.05)); self.p.button(b, false); } "both" => { self.p.button(Button::Down, true); self.p.button(Button::Power, true); self.pass(n(1)); self.p.button(Button::Power, false); self.p.button(Button::Down, false); }
            "open" => self.p.launch(w[1]), "go" => self.p.does(sysboard::acts::Msg::Go(w[1].into(), w[2..].join(" "))), "setup" => { let l = tongue::which(); let at = std::env::var("ASTRA_TRY").ok().and_then(|b| sysboard::me::Place::read(&serde_json::json!({ "dir": std::env::temp_dir().join("astra-try-me"), "base": b, "version": "27.2", "model": "samsung SM-S928B", "name": "Galaxy S24 Ultra", "parts": { "product": "R5CX00000AB", "mac": "a4:75:b9:01:02:03" } }))); if let Some(p) = &at { p.begin(); } self.p.begin(&l, at); } "sys" => { let (k, v) = l[4..].split_once(' ').unwrap_or((&l[4..], "null")); let s = self.p.host.sys_mut(); let mut m = serde_json::to_value(&*s).unwrap(); m[k] = serde_json::from_str(v).expect("no JSON"); *s = serde_json::from_value(m).expect("not of this kind"); self.p.fresh(); } "page" => self.p.page(w[1]), "pack" => { if let Some(i) = gfx::assets::picture("weather") { gfx::assets::put("pack", i); } let q = &mut self.p.host.sys_mut().pack; *q = sysboard::host::Pack { id: "orbita".into(), name: "Orbita".into(), by: "Studio Marea".into(), version: "1.4".into(), about: "Un diario del cielo: le stelle che hai visto, e quando.".into(), had: String::new(), allow: ["network", "photos", "place", "notes"].map(String::from).to_vec(), market: true, state: String::new(), wrong: String::new() }; match w[1] { "old" => q.had = "1.2".into(), "wrong" => q.wrong = "This app is for computers with astraOS.".into(), "web" => q.market = false, s @ ("goes" | "done") => q.state = s.into(), _ => {} } self.p.pack(); } "rom" => { let r = &mut self.p.host.sys_mut().rom; r.state = if w[1] == "none" { String::new() } else { w[1].into() }; r.far = 0.42; self.p.fresh(); } "plug" => { let s = self.p.host.sys_mut(); s.charging = true; s.left = 47; } "unplug" => self.p.host.sys_mut().charging = false, "unlock" => { self.p.known(); self.p.unlock(); } "known" => self.p.known(), "light" => { self.p.host.sys_mut().dark = false; self.p.fresh(); } "dark" => { self.p.host.sys_mut().dark = true; self.p.fresh(); }
            "say" => { self.p.host_said(w[1], &w[2..].join(" ")); }
            "market" => { let b = w[1].to_string(); for _ in 0..3 { self.serve(&b); self.pass(0.1); } }
            "have" => { self.p.shop.tell("have", &serde_json::from_str(&l[5..]).unwrap()); self.p.renew(); } "job" => { self.p.shop.tell("job", &serde_json::json!([w[1], n(2), w.get(3).unwrap_or(&"")])); self.p.renew(); }
            "offer" => { self.p.host.sys_mut().offer = serde_json::from_str(&l[6..]).expect("not an offer"); self.p.pack(); } "boot" => boot(&self.out, &mut self.r), "card" => { let img = self.img.clone(); let mut c = Rec::new(img.w, img.h, 1.0); card(&mut c, img.w as f32, img.h as f32); self.r.draw(&c.list, &img, &[], true); std::fs::write(self.out.join(format!("{}.png", w[1])), img.png()).unwrap(); } "draw" => self.draw(), "real" => std::thread::sleep(std::time::Duration::from_secs_f32(n(1))), "shot" => self.shot(w[1]), "film" => { self.film = Some((w[1].into(), 1.0 / n(2).max(1.0), 0.0, 0)); self.pass(n(3)); self.film = None; } "speed" => { let mut t = std::mem::take(&mut self.took); t.sort_by(f32::total_cmp); if !t.is_empty() { println!("{} pictures, middle {:.1} ms, longest {:.1} ms", t.len(), t[t.len() / 2], t[t.len() - 1]); } }
            x => { eprintln!("what is \"{x}\"?"); std::process::exit(2); }
        }
    }
}
/// The pictures of the start (bootanimation.zip): the name comes out of the dark, then breathes until the system is there.
fn boot(out: &std::path::Path, r: &mut Renderer) {
    use gfx::{geom::rect, hex}; let l = gfx::assets::picture("logo_white").expect("logo_white"); let (w, h, s) = (640.0f32, 240.0f32, 430.0f32); let t = s * l.h as f32 / l.w as f32; let img = Image::new(w as i32, h as i32);
    for (part, many) in [(0, 36), (1, 84)] { let d = out.join(format!("part{part}")); std::fs::create_dir_all(&d).unwrap(); for i in 0..many {
        let k = i as f32 / many as f32; let (a, z) = if part == 0 { let e = 1.0 - (1.0 - k).powi(3); (e, 0.90 + 0.10 * e) } else { (0.70 + 0.30 * (k * std::f32::consts::TAU).cos(), 1.0) };
        let mut c = Rec::new(w as i32, h as i32, 1.0); c.fill(rect(0.0, 0.0, w, h), 0.0, hex(0x000000)); let q = rect((w - s * z) / 2.0, (h - t * z) / 2.0, s * z, t * z); c.fade(a.min(1.0)); c.image(&l, None, q, 0.0, None); r.draw(&c.list, &img, &[], true); std::fs::write(d.join(format!("{i:03}.png")), img.png()).unwrap();
    } }
    std::fs::write(out.join("desc.txt"), "640 240 60\nc 1 0 part0\nc 0 0 part1\n").unwrap();
}
/// astraOS's picture among other systems (mobile/oneos), in the colours of the page of updates.
fn card(c: &mut Rec, w: f32, h: f32) {
    use gfx::{geom::rect, hex, white, Paint}; c.fill(rect(0.0, 0.0, w, h), 0.0, hex(0x07060d)); let z = w.max(h);
    for (x, y, r, k) in [(0.10, 0.14, 0.50, 0x85298f), (0.96, 0.10, 0.50, 0x0f8f62), (0.55, 0.78, 0.52, 0x30349f)] { let r = z * r; let k = hex(k); c.fill(rect(w * x - r, h * y - r, r * 2.0, r * 2.0), r, Paint::Radial((0.5, 0.5), 0.5, vec![(0.0, k), (0.5, k.with_a(0.45)), (1.0, k.with_a(0.0))])); }
    let l = gfx::assets::picture("logo_white").expect("logo_white"); let s = w * 0.66; let t = s * l.h as f32 / l.w as f32; let _ = white(1.0); c.image(&l, None, rect((w - s) / 2.0, (h - t) / 2.0, s, t), 0.0, None);
}
fn main() {
    let (mut size, mut scale, mut lang, mut light, mut out, mut script) = ((1440, 3120), 3.75, "it".to_string(), false, PathBuf::from("."), None); let mut a = std::env::args().skip(1);
    while let Some(k) = a.next() { let mut v = || a.next().unwrap_or_default(); match k.as_str() { "--size" => { let s = v(); let (w, h) = s.split_once('x').expect("WxH"); size = (w.parse().unwrap(), h.parse().unwrap()); } "--scale" => scale = v().parse().unwrap(), "--lang" => lang = v(), "--light" => light = true, "--out" => out = v().into(), "--script" => script = Some(v()), k => { eprintln!("what is {k}?"); std::process::exit(2); } } }
    tongue::set(&lang); let _ = std::fs::create_dir_all(&out); let img = Image::new(size.0, size.1); let mut p = Phone::new(size.0 as f32 / scale, size.1 as f32 / scale, scale, Box::new(Demo::new())); let wall = if light { "wallpapers/wallpaper_light.png" } else { "wallpapers/wallpaper_dark.png" }; p.wall = gfx::assets::picture(wall).map(|i| i.ground(size.0, size.1)); if light { p.host.sys_mut().dark = false; }
    let mut r = Run { p, out, r: Renderer::default(), img, film: None, at: [0.0; 2], took: vec![] }; r.pass(0.1); let s = script.map_or("shot lock\nunlock\nwait 1.5\nshot home".into(), |f| std::fs::read_to_string(f).expect("no script")); for l in s.lines() { r.line(l.trim()); }
}
