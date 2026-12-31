//! What Miria is made of: her mind, which comes in three sizes, her ear, and a
//! voice for every language she speaks (a language pack). All of it is fetched
//! when it is wanted and stays on this computer.
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

#[derive(Clone, Copy, Debug)]
pub struct Model { pub id: &'static str, pub about: &'static str, pub size: f64, pub ram: f32 }
pub const LIGHT: Model = Model { id: "light", about: "Fast. For simple questions and commands, on any computer.", size: 1.28e9, ram: 4.0 };
pub const MEDIUM: Model = Model { id: "medium", about: "Balanced. Good understanding with fast responses.", size: 2.74e9, ram: 8.0 };
pub const EXTRA: Model = Model { id: "extra", about: "Most capable. For longer texts and complex questions.", size: 5.68e9, ram: 16.0 };
pub const ALL: [Model; 3] = [LIGHT, MEDIUM, EXTRA];
impl Model { pub fn best(&self, ram: f32) -> &'static str { if ram > 15.0 { "medium" } else { "light" } } }

/// A file as it has to be: what is not exactly this is thrown away.
struct File { name: &'static str, url: &'static str, size: u64, sha: &'static str }
macro_rules! f { ($n:expr, $u:expr, $s:expr, $h:expr) => { File { name: $n, url: $u, size: $s, sha: $h } } }
macro_rules! hf { ($r:expr) => { concat!("https://huggingface.co/", $r) } }
macro_rules! say { ($r:expr) => { concat!("https://huggingface.co/rhasspy/piper-voices/resolve/6f75de497640247e030d7607ac2a5fe335b6f8e9/", $r) } }
// Qwen 3.5 (Apache 2.0), made small by Unsloth
const MINDS: [File; 3] = [
    f!("miria-light.gguf", hf!("unsloth/Qwen3.5-2B-GGUF/resolve/f6d5376be1edb4d416d56da11e5397a961aca8ae/Qwen3.5-2B-Q4_K_M.gguf"), 1280835840, "aaf42c8b7c3cab2bf3d69c355048d4a0ee9973d48f16c731c0520ee914699223"),
    f!("miria-medium.gguf", hf!("unsloth/Qwen3.5-4B-GGUF/resolve/e87f176479d0855a907a41277aca2f8ee7a09523/Qwen3.5-4B-Q4_K_M.gguf"), 2740937888, "00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4"),
    f!("miria-extra.gguf", hf!("unsloth/Qwen3.5-9B-GGUF/resolve/3885219b6810b007914f3a7950a8d1b469d598a5/Qwen3.5-9B-Q4_K_M.gguf"), 5680522464, "03b74727a860a56338e042c4420bb3f04b2fec5734175f4cb9fa853daf52b7e8"),
];
// Whisper (MIT)
const EAR: File = f!("miria-ear.bin", hf!("ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-small-q5_1.bin"), 190085487, "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb");
// Piper (MIT) with eSpeak NG (GPL-3.0), a program of its own
#[cfg(target_arch = "aarch64")] const MOUTH: File = f!("voice.tar.gz", "https://github.com/rhasspy/piper/releases/download/2023.11.14-2/piper_linux_aarch64.tar.gz", 26004717, "fea0fd2d87c54dbc7078d0f878289f404bd4d6eea6e7444a77835d1537ab88eb");
#[cfg(not(target_arch = "aarch64"))] const MOUTH: File = f!("voice.tar.gz", "https://github.com/rhasspy/piper/releases/download/2023.11.14-2/piper_linux_x86_64.tar.gz", 26460462, "a50cb45f355b7af1f6d758c1b360717877ba0a398cc8cbe6d2a7a3a26e225992");
// The voices: all free to use (public domain, CC0; the French one CC BY 4.0, SIWIS)
const VOICES: [(&str, File, File); 7] = [
    ("en", f!("voice-en.onnx", say!("en/en_US/ljspeech/medium/en_US-ljspeech-medium.onnx"), 63531379, "6f52a751e2349abe7a76735eb09dc1875298c77ea2342ffd2fef79ff81b87f22"), f!("voice-en.onnx.json", say!("en/en_US/ljspeech/medium/en_US-ljspeech-medium.onnx.json"), 4972, "141d612cc0a95ed7efc1ca936b845c2364967f2e9217c5dbfcf69fc4d6c65860")),
    ("it", f!("voice-it.onnx", say!("it/it_IT/paola/medium/it_IT-paola-medium.onnx"), 63221984, "f9b8658aa8c01f8280aa88488f6e7643a639b6225a81514c40440a01f6364a20"), f!("voice-it.onnx.json", say!("it/it_IT/paola/medium/it_IT-paola-medium.onnx.json"), 6114, "10e46e8534dd2d4051f1534ba6542f189f854454acea44a6d45ff464a83260fa")),
    ("es", f!("voice-es.onnx", say!("es/es_ES/davefx/medium/es_ES-davefx-medium.onnx"), 63221984, "d2c9224e122321aac3c33343957fff4d0f465226cb74c66b0f520ca3f8c0dd07"), f!("voice-es.onnx.json", say!("es/es_ES/davefx/medium/es_ES-davefx-medium.onnx.json"), 6175, "7d82d069eccca0f87963bd23c33166fe1ef6d24a6b231543931bfe692397f256")),
    ("fr", f!("voice-fr.onnx", say!("fr/fr_FR/siwis/medium/fr_FR-siwis-medium.onnx"), 63221984, "b1d946fd68d0347155fa59bce0a018924abbef3c1561181db45ca463d83963ef"), f!("voice-fr.onnx.json", say!("fr/fr_FR/siwis/medium/fr_FR-siwis-medium.onnx.json"), 6369, "3b3efdbcdcae930c40d8255527170ec5c87bf05e510b67f53d75fd028df40f43")),
    ("de", f!("voice-de.onnx", say!("de/de_DE/thorsten/medium/de_DE-thorsten-medium.onnx"), 63221984, "fd270eb3d1ebf91d763f8a0f949b1b1bebdfefaea18c3aaf8577dd34536e064f"), f!("voice-de.onnx.json", say!("de/de_DE/thorsten/medium/de_DE-thorsten-medium.onnx.json"), 6455, "e5bb7410dcbbcc0be6f4544f6bc66612b315ab5cb3099ec44bb46d860bc7cca9")),
    ("pt", f!("voice-pt.onnx", say!("pt/pt_BR/faber/medium/pt_BR-faber-medium.onnx"), 63221984, "75e913eb463db0b6ac7ddf68d3e4c9ac19ace36dc3b710a81039b448352b8ffc"), f!("voice-pt.onnx.json", say!("pt/pt_BR/faber/medium/pt_BR-faber-medium.onnx.json"), 6257, "6b6801319e5a70aa4d75c63343515f55d1cd671ecd1ac511586bc16216812261")),
    ("ru", f!("voice-ru.onnx", say!("ru/ru_RU/denis/medium/ru_RU-denis-medium.onnx"), 63221984, "879bc365cb14d1380e3f5ed6044162ccf54c99f6161871569b7f830aec3ce841"), f!("voice-ru.onnx.json", say!("ru/ru_RU/denis/medium/ru_RU-denis-medium.onnx.json"), 6196, "5891b94580ae739a8cdc5d17591db6800333f85164d13599aca893883d99b9eb")),
];

pub fn dir() -> PathBuf { crate::conf::home().join(".local/share/astra/models") }
/// The language pack for a language ("voice-it"), if there is one.
pub fn pack(lang: &str) -> Option<String> { VOICES.iter().find(|v| lang.split(['-', '_']).next() == Some(v.0)).map(|v| format!("voice-{}", v.0)) }
fn packs() -> impl Iterator<Item = String> { VOICES.iter().map(|v| format!("voice-{}", v.0)) }
/// What belongs to a part: "light", "medium", "extra", "ear" or a language pack. The mouth is of all packs.
fn files(id: &str) -> Vec<&'static File> {
    static E: File = EAR; static M: File = MOUTH; static T: [File; 3] = MINDS; static V: [(&str, File, File); 7] = VOICES;
    match id { "light" => vec![&T[0]], "medium" => vec![&T[1]], "extra" => vec![&T[2]], "ear" => vec![&E], id => id.strip_prefix("voice-").and_then(|l| V.iter().find(|v| v.0 == l)).map_or(vec![], |v| vec![&M, &v.1, &v.2]) }
}
/// (the archive of the voice is not kept: what was in it is)
fn here(f: &File) -> bool { if f.name.ends_with(".gz") { mouth().is_file() } else { dir().join(f.name).is_file() } }
pub fn mouth() -> PathBuf { dir().join("piper/piper") }
pub fn ear() -> PathBuf { dir().join(EAR.name) }
/// The voice for this language, if it is here.
pub fn voice(lang: &str) -> Option<PathBuf> { let p = pack(lang)?; there(&p).then(|| dir().join(format!("{p}.onnx"))) }
/// The mouth knows sounds of one sign only, while the lists of the voices have
/// some of two ("aɪ"): it would end without a word. It never makes those, so
/// they are taken out of the list.
pub fn mend(voice: &std::path::Path) {
    let p = PathBuf::from(format!("{}.json", voice.display())); let Some(s) = std::fs::read(&p).ok().and_then(|b| mended(&b)) else { return };
    let n = p.with_extension("new"); if std::fs::write(&n, s).and_then(|_| std::fs::rename(&n, &p)).is_err() { let _ = std::fs::remove_file(&n); crate::log("miria: the list of a voice could not be written"); }
}
fn mended(b: &[u8]) -> Option<Vec<u8>> { let mut v: Value = serde_json::from_slice(b).ok()?; let m = v["phoneme_id_map"].as_object_mut()?; let n = m.len(); m.retain(|k, _| k.chars().count() == 1); (m.len() < n).then(|| serde_json::to_vec(&v).ok())? }
pub fn there(id: &str) -> bool { let f = files(id); !f.is_empty() && f.into_iter().all(here) }
/// The chosen mind, or another that is here.
pub fn usable(want: &str) -> Option<PathBuf> { [want, "medium", "light", "extra"].into_iter().find(|i| ALL.iter().any(|m| m.id == *i) && there(i)).map(|i| dir().join(format!("miria-{i}.gguf"))) }
/// Her programs, in the make that is quickest on this processor.
pub fn engine(name: &str) -> PathBuf {
    if let Some(d) = std::env::var_os("ASTRA_ENGINE") { return PathBuf::from(d).join(name); }
    #[cfg(target_arch = "x86_64")]
    let l = if is_x86_feature_detected!("avx512f") && is_x86_feature_detected!("avx512bw") && is_x86_feature_detected!("avx512dq") && is_x86_feature_detected!("avx512vl") && is_x86_feature_detected!("avx512cd") && is_x86_feature_detected!("avx512vbmi") && is_x86_feature_detected!("avx512vnni") { "v4" } else if is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma") && is_x86_feature_detected!("f16c") && is_x86_feature_detected!("bmi2") { "v3" } else { "v2" };
    #[cfg(target_arch = "aarch64")]
    let l = if std::arch::is_aarch64_feature_detected!("dotprod") && std::arch::is_aarch64_feature_detected!("fp16") { "a82" } else { "a80" };
    Path::new("/System/Core/miria").join(l).join(name)
}

/// How far each part is; below zero: -1 it did not arrive, -2 there is no room.
static AT: Mutex<Option<HashMap<String, f32>>> = Mutex::new(None);
static STOP: Mutex<Option<HashSet<String>>> = Mutex::new(None);
fn note(id: &str, v: Option<f32>) { let mut g = AT.lock().unwrap(); let m = g.get_or_insert_with(HashMap::new); match v { Some(v) => { m.insert(id.into(), v); } None => { m.remove(id); } } drop(g); crate::wake(); }
pub fn at(id: &str) -> Option<f32> { AT.lock().unwrap().as_ref().and_then(|m| m.get(id).copied()) }
fn stopped(id: &str) -> bool { STOP.lock().unwrap().as_ref().is_some_and(|s| s.contains(id)) }
pub fn state(ram: f32) -> Value {
    let mut o = serde_json::Map::new(); for m in ALL { o.insert(m.id.into(), json!({ "size": m.size, "there": there(m.id), "at": at(m.id), "about": m.about, "fits": ram + 0.6 >= m.ram, "ram": m.ram.ceil(), "best": m.best(ram) == m.id })); }
    for id in std::iter::once("ear".to_string()).chain(packs()) { let v = json!({ "size": size(&id), "there": there(&id), "at": at(&id) }); o.insert(id, v); } o.into()
}
/// What is still to be fetched of a part, or what it takes when it is here (the mouth, which they share, is not counted then).
pub fn size(id: &str) -> u64 { let all = there(id); files(id).into_iter().filter(|f| f.name != MOUTH.name || !all && !here(f)).map(|f| f.size).sum() }
/// Whoever removes the English voice does not find it here again tomorrow.
fn unwanted() -> PathBuf { dir().join("no-english") }
pub fn drop_it(id: &str) {
    stop(id); for f in files(id) { if f.name != MOUTH.name { let _ = std::fs::remove_file(dir().join(f.name)); let _ = std::fs::remove_file(part(f)); } }
    if id.starts_with("voice-") { if id == "voice-en" { let _ = std::fs::write(unwanted(), ""); } if !packs().any(|p| there(&p) || busy(&p)) { let _ = std::fs::remove_dir_all(dir().join("piper")); } } else { crate::brain::rest(); }
}
fn busy(id: &str) -> bool { at(id).is_some_and(|a| a >= 0.0) }
/// No longer wanted while it is on its way.
pub fn stop(id: &str) { if busy(id) { STOP.lock().unwrap().get_or_insert_with(HashSet::new).insert(id.into()); } else { note(id, None); } }
fn part(f: &File) -> PathBuf { dir().join(format!("{}.part", f.name)) }
fn long(p: &Path) -> u64 { std::fs::metadata(p).map_or(0, |d| d.len()) }
fn room() -> u64 { use std::os::unix::ffi::OsStrExt; let Ok(c) = std::ffi::CString::new(dir().as_os_str().as_bytes()) else { return u64::MAX }; let mut s: libc::statvfs = unsafe { std::mem::zeroed() }; if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 { return u64::MAX; } s.f_bavail as u64 * s.f_frsize as u64 }

/// Brings a part here. What a stop has left is gone on with.
pub fn get(id: &str) {
    let l = files(id); if l.is_empty() || there(id) || busy(id) { return; } if id == "voice-en" { let _ = std::fs::remove_file(unwanted()); }
    if let Some(s) = STOP.lock().unwrap().as_mut() { s.remove(id); } note(id, Some(0.0)); let id = id.to_string();
    std::thread::spawn(move || {
        let _ = std::fs::create_dir_all(dir()); for f in &l { if !here(f) { let _ = std::fs::OpenOptions::new().create(true).append(true).open(part(f)); } } let l: Vec<_> = l.into_iter().filter(|f| !here(f)).collect(); let all: u64 = l.iter().map(|f| f.size).sum(); let mut done = 0; let mut end = None;
        for f in &l { if let Err(e) = alone(&id, f, done, all) { end = Some(e); break; } done += f.size; }
        // (another pack may be waiting for the mouth)
        if end == Some(0.0) { let others = packs().any(|p| p != id && busy(&p)); for f in l { if f.name != MOUTH.name || !others { let _ = std::fs::remove_file(part(f)); } } }
        crate::log(&format!("miria {id}: {}", match end { None => "here", Some(0.0) => "stopped", Some(-2.0) => "no room", _ => "did not arrive" })); note(&id, end.filter(|e| *e < 0.0));
    });
}
/// Two packs that are fetched together do not both write the mouth: the second waits, and then it is there.
fn alone(id: &str, f: &File, before: u64, all: u64) -> Result<(), f32> {
    static ONE: Mutex<()> = Mutex::new(()); if f.name != MOUTH.name { return fetch(id, f, before, all); }
    loop { match ONE.try_lock() { Ok(_g) => return if here(f) { Ok(()) } else { fetch(id, f, before, all) }, Err(std::sync::TryLockError::Poisoned(_)) => return Err(-1.0), Err(_) => {} } if stopped(id) { return Err(0.0); } std::thread::sleep(Duration::from_millis(300)); }
}
fn fetch(id: &str, f: &File, before: u64, all: u64) -> Result<(), f32> {
    let p = part(f); let name = p.display().to_string(); if room() < f.size.saturating_sub(long(&p)) + (1 << 30) { return Err(-2.0); }
    for _ in 0..5 {
        if long(&p) < f.size {
            let mut c = std::process::Command::new("curl").args(["-fsSL", "--proto", "=https", "--connect-timeout", "20", "--speed-limit", "2000", "--speed-time", "45", "--retry", "8", "--retry-delay", "3", "-C", "-", "-o", &name, f.url]).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().map_err(|_| -1.0f32)?;
            let ok = loop {
                std::thread::sleep(Duration::from_millis(300)); note(id, Some((((before + long(&p)) as f64 / all as f64) as f32).min(0.995)));
                if stopped(id) { let _ = c.kill(); let _ = c.wait(); let _ = std::fs::remove_file(&p); return Err(0.0); } if let Ok(Some(s)) = c.try_wait() { break s.success(); }
            };
            if !ok { for _ in 0..12 { if stopped(id) { let _ = std::fs::remove_file(&p); return Err(0.0); } std::thread::sleep(Duration::from_millis(350)); } continue; }
        }
        if crate::host::run("sha256sum", &[&name]).split_whitespace().next() == Some(f.sha) {
            if !f.name.ends_with(".gz") { return std::fs::rename(&p, dir().join(f.name)).map_err(|_| -1.0); }
            let ok = crate::host::ok("tar", &["-xzf", &name, "-C", &dir().display().to_string()]); let _ = std::fs::remove_file(&p); return if ok && mouth().is_file() { Ok(()) } else { Err(-1.0) };
        }
        let _ = std::fs::remove_file(&p);
    }
    Err(-1.0)
}
/// What did not arrive is tried again now and then.
pub fn again() { for id in ["light", "medium", "extra", "ear"].into_iter().map(String::from).chain(packs()) { if at(&id) == Some(-1.0) && files(&id).iter().any(|f| part(f).exists()) { get(&id); } } }
/// English, which she always has, and the language of the system.
pub fn voices(lang: &str) { get("voice-en"); if let Some(p) = pack(lang) { get(&p); } }
/// What was begun and not finished, or was asked for in the setup, goes on.
pub fn resume(lang: &str, on: bool, voice: bool) {
    let first = crate::conf::dir().join("first.json"); let mut want: Vec<String> = vec![]; if let Some(v) = std::fs::read(&first).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) { if let Some(m) = v["model"].as_str() { want.push(m.into()); } let _ = std::fs::remove_file(&first); }
    if !on { return; } for m in ALL { if files(m.id).iter().any(|f| part(f).exists()) && !want.iter().any(|w| w == m.id) { want.push(m.id.into()); } }
    let begun = !want.is_empty() || part(&EAR).exists(); if begun { want.push("ear".into()); } for w in want { get(&w); }
    if voice { for p in packs() { if files(&p)[1..].iter().any(|f| part(f).exists()) { get(&p); } } if begun { voices(lang); }
        // (up to 27.0 there was only the voice of the system's language)
        else if mouth().is_file() && !unwanted().exists() { get("voice-en"); } }
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn sounds_of_one_sign() {
        let v = mended(r#"{"audio":{"sample_rate":22050},"phoneme_id_map":{"a":[14],"aɪ":[161],"ɪ":[74],"_":[0]}}"#.as_bytes()).unwrap(); let v: Value = serde_json::from_slice(&v).unwrap();
        assert_eq!(v, json!({ "audio": { "sample_rate": 22050 }, "phoneme_id_map": { "a": [14], "ɪ": [74], "_": [0] } })); assert!(mended(&serde_json::to_vec(&v).unwrap()).is_none() && mended(b"no").is_none());
    }
    #[test] fn a_pack_for_a_language() {
        assert_eq!(pack("it").as_deref(), Some("voice-it")); assert_eq!(pack("pt_BR").as_deref(), Some("voice-pt")); assert_eq!(pack("nl"), None); assert_eq!(pack(""), None);
        for p in packs() { let f = files(&p); assert_eq!((f.len(), f[0].name), (3, MOUTH.name)); assert_eq!(f[1].name, format!("{p}.onnx")); assert_eq!(f[2].name, format!("{p}.onnx.json")); assert!(f[1].url.contains(&format!("/{}/", &p[6..]))); } assert!(files("voice-").is_empty() && files("voice").is_empty());
    }
}
