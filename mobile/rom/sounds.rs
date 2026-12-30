//! What a phone with astraOS sounds like: `rustc -O sounds.rs && ./sounds OUT` writes ringtones, sounds for notices and alarms and
//! the small ones of the system as WAV files, in the folders in which Android looks for them. Nothing is recorded: the bells are
//! those of the computer (sysboard/src/sound.rs), the longer pieces are played here on instruments of a few lines, in a small room.
#![allow(dead_code)]
#[path = "../../sysboard/src/sound.rs"]
mod sound;
use std::f32::consts::TAU;
const R: f32 = 48000.0;

#[derive(Clone, Copy)] enum By { Bell, Wood, Glass, Pad, Pluck, Low }
/// The frequency of a note: 0 is the A of 440, a step is a half tone.
fn hz(n: f32) -> f32 { 440.0 * 2f32.powf(n / 12.0) }
struct Piece { l: Vec<f32>, r: Vec<f32> }
impl Piece {
    fn new(len: f32) -> Piece { let n = (len * R) as usize; Piece { l: vec![0.0; n], r: vec![0.0; n] } }
    /// A note: when (seconds), which, how loud, on what, and from where (-1 left, 1 right).
    fn note(&mut self, at: f32, n: f32, vol: f32, by: By, side: f32) {
        let f = hz(n); let a = (at * R) as usize; let (gl, gr) = ((0.5 - side * 0.35).sqrt(), (0.5 + side * 0.35).sqrt()); let mut last = 0.0f32; let mut line: Vec<f32> = vec![]; let mut seed = 7u32 + a as u32;
        if let By::Pluck = by { line = (0..(R / f) as usize).map(|_| { seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); (seed >> 16) as f32 / 32768.0 - 1.0 }).collect(); }
        for i in a..self.l.len() {
            let k = i - a; let t = k as f32 / R; let w = TAU * f * t; let on = 1.0 - (-t * 500.0).exp();
            let (v, e) = match by {
                By::Bell => (w.sin() + 0.35 * (2.0 * w).sin() * (-t * 9.0).exp() + 0.12 * (3.01 * w).sin() * (-t * 16.0).exp(), (-t * 4.2).exp()),
                By::Wood => (w.sin() + 0.5 * (3.93 * w).sin() * (-t * 38.0).exp() + 0.12 * (9.2 * w).sin() * (-t * 90.0).exp(), (-t * 6.5).exp()),
                By::Glass => (w.sin() * 0.8 + 0.3 * (2.76 * w).sin() * (-t * 6.0).exp() + 0.18 * (5.4 * w).sin() * (-t * 14.0).exp(), (-t * 2.8).exp()),
                By::Pad => { let d = 0.6 * (TAU * 0.23 * t).sin(); ((w + d).sin() + 0.5 * (w * 1.004 - d).sin() + 0.22 * (2.0 * w).sin(), (1.0 - (-t * 5.0).exp()) * (-t * 1.1).exp() * 0.6) }
                By::Pluck => { let p = k % line.len(); let v = line[p]; let x = 0.5 * (v + last) * 0.9965; line[p] = x; last = v; (v * 1.4, (-t * 1.4).exp()) }
                By::Low => (w.sin() + 0.25 * (2.0 * w).sin(), (-t * 3.4).exp()),
            };
            if e < 0.0004 && t > 0.1 { break; } let s = v * e * on * vol; self.l[i] += s * gl * 1.4; self.r[i] += s * gr * 1.4;
        }
    }
    /// The room around it: a few echoes that lose their edge.
    fn room(mut self, wet: f32) -> Piece {
        for (ch, d) in [(0, [1557usize, 1617, 1491, 1422]), (1, [1580, 1640, 1514, 1445])] {
            let dry = if ch == 0 { self.l.clone() } else { self.r.clone() }; let mut out = vec![0f32; dry.len()];
            for z in d { let mut b = vec![0f32; z * 2]; let mut lp = 0.0; let n = b.len(); for (i, x) in dry.iter().enumerate() { let y = b[i % n]; lp = y * 0.72 + lp * 0.28; b[i % n] = x + lp * 0.74; out[i] += y * 0.25; } }
            for z in [225usize, 556] { let mut b = vec![0f32; z]; for (i, o) in out.iter_mut().enumerate() { let y = b[i % z]; let x = *o; *o = y - x * 0.5; b[i % z] = x + y * 0.5; } }
            let to = if ch == 0 { &mut self.l } else { &mut self.r }; for (t, o) in to.iter_mut().zip(out) { *t += o * wet; }
        } self
    }
    fn wav(mut self) -> Vec<u8> {
        // as loud as each other, and out without a click
        let top = self.l.iter().chain(&self.r).fold(0f32, |a, b| a.max(b.abs())).max(0.001); let n = self.l.len(); let tail = (R * 0.05) as usize;
        for c in [&mut self.l, &mut self.r] { for (i, v) in c.iter_mut().enumerate() { *v = (*v / top * 1.15).tanh() * 0.9; if n - i < tail { *v *= (n - i) as f32 / tail as f32; } } }
        let d = (n * 4) as u32; let mut b = Vec::with_capacity(44 + n * 4); b.extend(b"RIFF"); b.extend((36 + d).to_le_bytes()); b.extend(b"WAVEfmt "); b.extend(16u32.to_le_bytes()); b.extend(1u16.to_le_bytes()); b.extend(2u16.to_le_bytes()); b.extend((R as u32).to_le_bytes()); b.extend((R as u32 * 4).to_le_bytes()); b.extend(4u16.to_le_bytes()); b.extend(16u16.to_le_bytes()); b.extend(b"data"); b.extend(d.to_le_bytes());
        for i in 0..n { for v in [self.l[i], self.r[i]] { b.extend(((v * 32000.0) as i16).to_le_bytes()); } } b
    }
}
/// A line of notes, one every `step` seconds; NAN is a rest.
fn run(p: &mut Piece, at: f32, step: f32, l: &[f32], vol: f32, by: By) { for (i, n) in l.iter().enumerate() { if !n.is_nan() { p.note(at + i as f32 * step, *n, vol * (1.0 - 0.12 * (i % 2) as f32), by, if i % 2 == 0 { -0.5 } else { 0.5 }); } } }
const O: f32 = f32::NAN;

fn main() {
    let to = std::path::PathBuf::from(std::env::args().nth(1).expect("where to?")); let put = |dir: &str, name: &str, b: Vec<u8>| { let d = to.join(dir); std::fs::create_dir_all(&d).unwrap(); std::fs::write(d.join(format!("{name}.wav")), b).unwrap(); };
    // ---- ringtones
    // (the one of the computer, twice, with something under it)
    let mut p = Piece::new(5.6); for s in [0.0, 2.8] { run(&mut p, s, 0.14, &[7.0, 11.0, 14.0, 19.0], 0.5, By::Bell); run(&mut p, s + 0.9, 0.14, &[14.0, 19.0], 0.45, By::Bell); p.note(s, -17.0, 0.4, By::Low, 0.0); p.note(s, -5.0, 0.22, By::Pad, 0.0); p.note(s + 0.9, -10.0, 0.3, By::Low, 0.0); } put("ringtones", "Astra", p.room(0.3).wav());
    let mut p = Piece::new(7.2); for (k, c) in [[3.0, 7.0, 10.0, 14.0], [0.0, 3.0, 7.0, 10.0], [-4.0, 0.0, 3.0, 7.0], [-2.0, 2.0, 5.0, 9.0]].iter().enumerate() { let s = k as f32 * 1.7; for (i, n) in c.iter().enumerate() { p.note(s, n - 12.0, 0.2, By::Pad, i as f32 * 0.4 - 0.6); } run(&mut p, s, 0.2125, &[c[0] + 12.0, c[1] + 12.0, c[2] + 12.0, c[3] + 12.0, c[2] + 12.0, c[1] + 12.0, c[2] + 12.0, O], 0.3, By::Glass); } put("ringtones", "Aurora", p.room(0.45).wav());
    let mut p = Piece::new(6.0); for (k, b) in [-9.0, -9.0, -14.0, -12.0].iter().enumerate() { let s = k as f32 * 1.44; p.note(s, b - 12.0, 0.5, By::Low, 0.0); p.note(s + 0.54, b - 12.0, 0.35, By::Low, 0.0); run(&mut p, s, 0.18, &[3.0, 10.0, 15.0, 10.0, 17.0, 15.0, 10.0, 12.0], 0.4, By::Wood); } put("ringtones", "Orbita", p.room(0.25).wav());
    let mut p = Piece::new(5.4); for s in [0.0, 2.6] { run(&mut p, s, 0.09, &[22.0, 19.0, 15.0, 12.0, 10.0, 7.0, 3.0, 0.0], 0.36, By::Glass); p.note(s + 0.8, 3.0, 0.4, By::Bell, 0.3); p.note(s + 0.98, 7.0, 0.4, By::Bell, -0.3); p.note(s + 1.16, 15.0, 0.45, By::Bell, 0.0); p.note(s, -9.0, 0.25, By::Pad, 0.0); } put("ringtones", "Cometa", p.room(0.4).wav());
    let mut p = Piece::new(7.0); for (k, c) in [[-7.0, 0.0, 5.0, 9.0], [-9.0, 0.0, 3.0, 7.0], [-12.0, -5.0, 0.0, 4.0]].iter().enumerate() { let s = k as f32 * 2.1; run(&mut p, s, 0.35, &[c[0], c[1], c[2], c[3], c[2], c[1]], 0.5, By::Pluck); p.note(s, c[0] - 12.0, 0.3, By::Low, 0.0); } put("ringtones", "Marea", p.room(0.35).wav());
    let mut p = Piece::new(5.8); for s in [0.0, 2.72] { run(&mut p, s, 0.17, &[8.0, O, 8.0, 12.0, O, 15.0, O, 12.0, 17.0, O, 15.0, 12.0, 8.0, O, 10.0, O], 0.5, By::Wood); run(&mut p, s, 0.68, &[-16.0, -11.0, -9.0, -14.0], 0.4, By::Low); } put("ringtones", "Bosco", p.room(0.22).wav());
    let mut p = Piece::new(6.4); for (k, b) in [-12.0, -8.0, -5.0, -10.0].iter().enumerate() { let s = k as f32 * 1.52; for i in 0..4 { p.note(s + i as f32 * 0.38, *b, 0.35, By::Low, 0.0); } run(&mut p, s + 0.19, 0.19, &[b + 24.0, b + 31.0, b + 28.0, b + 36.0, b + 31.0, b + 28.0, O], 0.28, By::Pluck); } put("ringtones", "Neon", p.room(0.3).wav());
    let mut p = Piece::new(6.6); run(&mut p, 0.0, 0.42, &[0.0, 7.0, 9.0, 12.0, 9.0, 7.0, 4.0, O, 2.0, 7.0, 11.0, 14.0, 11.0, 7.0], 0.42, By::Bell); for (i, n) in [-12.0, -15.0, -17.0, -14.0].iter().enumerate() { p.note(i as f32 * 1.68, *n, 0.22, By::Pad, 0.0); } put("ringtones", "Lanterna", p.room(0.4).wav());

    // ---- notices
    put("notifications", "Astra", sound::wav("note")); put("notifications", "Petalo", sound::wav("came"));
    let few = |len: f32, l: &[(f32, f32, f32, By)], wet: f32| { let mut p = Piece::new(len); for (i, (a, n, v, by)) in l.iter().enumerate() { p.note(*a, *n, *v, *by, i as f32 % 3.0 * 0.4 - 0.4); } p.room(wet).wav() };
    put("notifications", "Goccia", few(1.0, &[(0.0, 15.0, 0.5, By::Wood), (0.08, 22.0, 0.45, By::Wood)], 0.35)); put("notifications", "Vetro", few(1.6, &[(0.0, 19.0, 0.4, By::Glass), (0.1, 26.0, 0.32, By::Glass)], 0.35));
    put("notifications", "Scintilla", few(1.2, &[(0.0, 12.0, 0.35, By::Bell), (0.06, 16.0, 0.35, By::Bell), (0.12, 19.0, 0.35, By::Bell), (0.18, 24.0, 0.3, By::Bell)], 0.35)); put("notifications", "Eco", few(1.6, &[(0.0, 10.0, 0.5, By::Bell), (0.22, 10.0, 0.2, By::Bell), (0.44, 10.0, 0.08, By::Bell)], 0.5));
    put("notifications", "Onda", few(1.6, &[(0.0, 3.0, 0.4, By::Pad), (0.05, 10.0, 0.4, By::Pluck), (0.16, 15.0, 0.4, By::Pluck)], 0.4)); put("notifications", "Perla", few(0.9, &[(0.0, 24.0, 0.45, By::Wood)], 0.45));

    // ---- alarms
    let mut p = Piece::new(4.0); for s in [0.0, 2.0] { run(&mut p, s, 0.16, &[12.0, 16.0, 19.0], 0.6, By::Bell); run(&mut p, s + 0.8, 0.16, &[12.0, 16.0, 19.0], 0.6, By::Bell); } put("alarms", "Astra", p.room(0.2).wav());
    let mut p = Piece::new(8.4); for (k, c) in [[0.0, 4.0, 7.0, 11.0], [-3.0, 0.0, 4.0, 7.0], [-7.0, -3.0, 0.0, 4.0], [-5.0, -1.0, 2.0, 7.0]].iter().enumerate() { let s = k as f32 * 2.0; for n in c { p.note(s, n - 12.0, 0.2 + k as f32 * 0.03, By::Pad, 0.0); } run(&mut p, s + 0.25, 0.25, &[c[1] + 12.0, c[2] + 12.0, c[3] + 12.0, c[2] + 12.0, c[1] + 12.0, O], 0.2 + k as f32 * 0.05, By::Glass); } put("alarms", "Alba", p.room(0.45).wav());
    let mut p = Piece::new(4.8); for s in [0.0, 1.2, 2.4, 3.6] { run(&mut p, s, 0.15, &[7.0, 12.0, 16.0, 19.0, 16.0, 12.0], 0.45, By::Wood); } put("alarms", "Rugiada", p.room(0.3).wav());
    let mut p = Piece::new(6.0); run(&mut p, 0.0, 0.7, &[7.0, 3.0, 5.0, -2.0, O, -2.0, 5.0], 0.5, By::Glass); run(&mut p, 0.0, 0.7, &[-5.0, -9.0, -7.0, -14.0, O, -14.0, -7.0], 0.35, By::Bell); put("alarms", "Campane", p.room(0.5).wav());
    let mut p = Piece::new(4.0); for i in 0..8 { let s = i as f32 * 0.5; p.note(s, 14.0, 0.55, By::Bell, -0.3); p.note(s + 0.12, 14.0, 0.55, By::Bell, 0.3); if i % 4 == 3 { p.note(s + 0.24, 21.0, 0.5, By::Bell, 0.0); } } put("alarms", "Faro", p.room(0.15).wav());

    // ---- the small ones; under the names that Android asks for them by
    for (n, w) in [("Unlock", "done"), ("LowBattery", "error"), ("camera_click", "shot"), ("VideoRecord", "listen"), ("VideoStop", "done"), ("NFCSuccess", "note"), ("NFCFailure", "error"), ("NFCInitiated", "listen"), ("InCallNotification", "came"), ("ChargingStarted", "came"), ("WirelessChargingStarted", "came"), ("Trusted", "done")] { put("ui", n, sound::wav(w)); }
    put("ui", "Lock", few(0.5, &[(0.0, 7.0, 0.3, By::Wood), (0.05, 0.0, 0.3, By::Wood)], 0.15)); put("ui", "camera_focus", few(0.3, &[(0.0, 27.0, 0.3, By::Wood)], 0.1));
    let click = |n: f32, v: f32| { let mut p = Piece::new(0.09); p.note(0.0, n, v, By::Wood, 0.0); let mut b = p.wav(); for i in (44..b.len()).step_by(2) { let x = (i16::from_le_bytes([b[i], b[i + 1]]) as f32 * v) as i16; b[i..i + 2].copy_from_slice(&x.to_le_bytes()); } b };
    for (n, h, v) in [("Effect_Tick", 20.0, 0.25), ("KeypressStandard", 17.0, 0.3), ("KeypressSpacebar", 12.0, 0.3), ("KeypressDelete", 14.0, 0.3), ("KeypressReturn", 10.0, 0.34), ("KeypressInvalid", 2.0, 0.3), ("Dock", 12.0, 0.4), ("Undock", 7.0, 0.4)] { put("ui", n, click(h, v)); }
    for n in ["start", "listen", "done", "error", "note", "came", "sent", "shot", "trash", "key"] { put("ui", &format!("astra_{n}"), sound::wav(n)); }
}
