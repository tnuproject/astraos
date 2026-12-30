//! Small sounds of the system. They are made here, not recorded: a few bells
//! that fade. Played with `pw-play`.
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
pub static MUTE: AtomicBool = AtomicBool::new(false);
const RATE: f32 = 48000.0;
pub fn make(notes: &[(f32, f32, f32)], len: f32) -> Vec<u8> {
    let n = (len * RATE) as usize; let mut s = vec![0f32; n]; for &(at, hz, vol) in notes { let a = (at * RATE) as usize; for (i, o) in s.iter_mut().enumerate().skip(a) { let t = (i - a) as f32 / RATE; let e = (1.0 - (-t * 400.0).exp()) * (-t * 7.0).exp(); let w = std::f32::consts::TAU * hz * t; *o += vol * e * (w.sin() + 0.35 * (2.0 * w).sin() * (-t * 9.0).exp() + 0.12 * (3.01 * w).sin() * (-t * 16.0).exp()); } }
    let mut b = Vec::with_capacity(44 + n * 4); let d = (n * 4) as u32; b.extend(b"RIFF"); b.extend((36 + d).to_le_bytes()); b.extend(b"WAVEfmt "); b.extend(16u32.to_le_bytes()); b.extend(1u16.to_le_bytes()); b.extend(2u16.to_le_bytes()); b.extend((RATE as u32).to_le_bytes()); b.extend((RATE as u32 * 4).to_le_bytes()); b.extend(4u16.to_le_bytes()); b.extend(16u16.to_le_bytes()); b.extend(b"data"); b.extend(d.to_le_bytes());
    for v in s { let q = ((v * 0.5).tanh() * 30000.0) as i16; b.extend(q.to_le_bytes()); b.extend(q.to_le_bytes()); } b
}
pub fn wav(what: &str) -> Vec<u8> { match what { "note" => make(&[(0.0, 880.0, 0.5), (0.09, 1318.5, 0.45)], 0.9), "start" => make(&[(0.0, 261.6, 0.35), (0.0, 392.0, 0.3), (0.12, 523.3, 0.35), (0.24, 659.3, 0.35), (0.4, 1046.5, 0.3)], 2.4), "listen" => make(&[(0.0, 659.3, 0.4), (0.07, 987.8, 0.4)], 0.5), "ring" => make(&[(0.0, 659.3, 0.42), (0.14, 830.6, 0.42), (0.28, 987.8, 0.42), (0.42, 1318.5, 0.4), (0.9, 987.8, 0.38), (1.04, 1318.5, 0.38)], 2.4), "sent" => make(&[(0.0, 783.99, 0.26), (0.045, 1174.7, 0.26), (0.09, 1568.0, 0.2)], 0.4), "came" => make(&[(0.0, 1174.7, 0.32), (0.08, 880.0, 0.3)], 0.5), "done" => make(&[(0.0, 987.8, 0.35), (0.07, 659.3, 0.35)], 0.5), "shot" => make(&[(0.0, 1760.0, 0.4), (0.05, 1174.7, 0.4)], 0.4), "alarm" => make(&[(0.0, 880.0, 0.6), (0.16, 1108.7, 0.6), (0.32, 1318.5, 0.6), (0.8, 880.0, 0.6), (0.96, 1108.7, 0.6), (1.12, 1318.5, 0.6)], 2.0), "key" => make(&[(0.0, 1396.9, 0.22), (0.0, 1975.5, 0.1)], 0.11), "error" => make(&[(0.0, 220.0, 0.5), (0.1, 196.0, 0.5)], 0.6), _ => make(&[(0.0, 740.0, 0.4)], 0.4) } }
pub fn play(what: &'static str) {
    if MUTE.load(Relaxed) || cfg!(not(target_os = "linux")) { return; } static D: OnceLock<std::path::PathBuf> = OnceLock::new(); let d = D.get_or_init(|| { let d = std::path::PathBuf::from(std::env::var("XDG_RUNTIME_DIR").unwrap_or("/tmp".into())).join("astra-sounds"); let _ = std::fs::create_dir_all(&d); d });
    let f = d.join(format!("{what}.wav")); std::thread::spawn(move || { if !f.exists() { let _ = std::fs::write(&f, wav(what)); } let _ = std::process::Command::new("pw-play").arg(&f).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status(); });
}
