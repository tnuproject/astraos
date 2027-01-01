//! A driver of astraOS Mobile is a driver: one part of a phone, for every phone that has it.
//!
//! astraOS Mobile is one image for all phones and holds no drivers. What a phone needs is
//! chosen by looking at it (`Report`), and laid into a small image of its own that Android
//! knows as `/oem`: an update of the system never touches it.
//!
//! A driver is a folder (as the source has it) or one signed file `Name.driver`, in the format
//! of the apps. In it are `driver.json` and layers: "sm8650" for a chip, "e3q" for one phone.
//! Those that fit are laid on top of each other, in the order that driver.json has them.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// When a layer is for a phone: every word that is given has to be true, of the values of a word any.
pub type When = BTreeMap<String, Vec<String>>;
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Layer { pub layer: String, #[serde(default)] pub when: When }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Driver {
    /// "display", "camera"
    pub name: String, pub version: String, /// what people call it
    pub words: String, pub what: String, #[serde(rename = "use")] pub layers: Vec<Layer>, /// what has to be on the phone; "a|b" is one or the other
    pub needs: BTreeMap<String, Vec<String>>, /// what works with it
    pub gives: Vec<String>, /// why it gives nothing yet
    #[serde(skip_serializing_if = "String::is_empty")] pub missing: String,
}
/// What was seen on a phone (probe.sh), one thing a line: "kind<tab>value".
#[derive(Clone, Debug, Default)]
pub struct Report { seen: BTreeMap<String, Vec<String>> }
impl Report {
    pub fn parse(t: &str) -> Report {
        let mut seen: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for l in t.lines() { if let Some((k, v)) = l.trim_end().split_once('\t') { let v = v.trim(); if !v.is_empty() && v.len() < 400 { seen.entry(k.trim().into()).or_default().push(v.into()); } } }
        Report { seen }
    }
    pub fn all(&self, kind: &str) -> &[String] { self.seen.get(kind).map(|v| v.as_slice()).unwrap_or(&[]) }
    pub fn one(&self, kind: &str) -> &str { self.all(kind).first().map(|s| s.as_str()).unwrap_or("") }
    pub fn has(&self, kind: &str, like: &str) -> bool { like.split('|').any(|l| self.all(kind).iter().any(|v| fits(l, v))) }
    fn meets(&self, w: &When) -> bool { w.iter().all(|(k, v)| v.iter().any(|l| self.has(k, l))) }
}
/// "Adreno 7*" fits "Adreno 750"; letters may be large or small.
pub fn fits(like: &str, v: &str) -> bool {
    fn go(l: &[u8], v: &[u8]) -> bool { match l.first() { None => v.is_empty(), Some(b'*') => (0..=v.len()).any(|i| go(&l[1..], &v[i..])), Some(c) => v.first().is_some_and(|x| x.eq_ignore_ascii_case(c)) && go(&l[1..], &v[1..]) } }
    if like.matches('*').count() > 4 { return false; } go(like.as_bytes(), v.as_bytes())
}
/// What a driver means for a phone.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Fit { /// it is not for this phone
    No, /// it is, and this is not there that it needs
    Lacks(Vec<String>), /// its layers
    Yes(Vec<String>) }
impl Driver {
    pub fn read(b: &[u8]) -> Result<Driver, String> {
        let c: Driver = serde_json::from_slice(b).map_err(|e| e.to_string())?; let plain = |s: &str| !s.is_empty() && s.len() < 40 && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c));
        if !plain(&c.name) || c.layers.is_empty() || c.layers.iter().any(|l| !plain(&l.layer)) { return Err(format!("{}: no name, or no layers", c.name)); } if c.layers.iter().any(|l| l.when.is_empty()) { return Err(format!("{}: a layer for every phone is a part of the system", c.name)); } Ok(c)
    }
    pub fn look(&self, r: &Report) -> Fit {
        let on: Vec<String> = self.layers.iter().filter(|l| r.meets(&l.when)).map(|l| l.layer.clone()).collect(); if on.is_empty() { return Fit::No; } if !self.missing.is_empty() { return Fit::Lacks(vec![self.missing.clone()]); }
        let not: Vec<String> = self.needs.iter().flat_map(|(k, v)| v.iter().filter(|l| !r.has(k, l)).map(move |l| format!("{k} {l}"))).collect(); if not.is_empty() { Fit::Yes(on) } else { Fit::Lacks(not) }
    }
}
/// Where a driver comes from: files by name, "e3q/oem.prop".
pub struct Source { pub driver: Driver, pub files: BTreeMap<String, Vec<u8>> }
impl Source {
    pub fn open(p: &Path) -> Result<Source, String> {
        let mut files = BTreeMap::new();
        if p.is_dir() { fn walk(d: &Path, base: &Path, to: &mut BTreeMap<String, Vec<u8>>) { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if p.is_dir() { walk(&p, base, to) } else if let (Ok(n), Ok(b)) = (p.strip_prefix(base), std::fs::read(&p)) { to.insert(n.to_string_lossy().replace('\\', "/"), b); } } } walk(p, p, &mut files); }
        else { let a = apkg::Apkg::open(p).map_err(|e| e.to_string())?; if a.check().is_none() { return Err("somebody changed this driver after it was made".into()); } for n in a.names().map(String::from).collect::<Vec<_>>() { if let Some(b) = a.read(&n) { files.insert(n, b); } } }
        let driver = Driver::read(files.get("driver.json").ok_or("no driver.json")?)?; Ok(Source { driver, files })
    }
    /// What it lays at /oem. There "over/product" is what the system lays over its own `/product` when it
    /// starts (mobile/rom/files, astra.rc): Android takes some values from there only.
    pub fn lay(&self, layers: &[String], to: &mut BTreeMap<String, Vec<u8>>) -> Result<(), String> {
        for l in layers { let pre = format!("{l}/"); for (n, b) in self.files.iter().filter(|f| f.0.starts_with(&pre)) {
            let n = &n[pre.len()..]; if n.split('/').any(|p| p == ".." || p.is_empty()) { return Err(format!("{n}: not a name")); } let mut words = n.split('/');
            match words.next().unwrap_or("") {
                "oem.prop" => { let t = String::from_utf8_lossy(b); if let Some(x) = t.lines().find(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with("ro.astraos.")) { return Err(format!("{}: {x} is not a driver's to say", self.driver.name)); } let e = to.entry("oem.prop".into()).or_default(); e.extend(format!("# {}\n", self.driver.name).bytes()); e.extend(b); }
                "overlay" if n.ends_with(".apk") => { to.insert(format!("over/product/overlay/{}-{l}-{}", self.driver.name, words.collect::<Vec<_>>().join("-")), b.clone()); }
                "overlay" => {} // (its source: drivers.py makes the .apk of it)
                "etc" | "over" => { if to.insert(n.into(), b.clone()).is_some() { eprintln!("{n}: laid again by {}", self.driver.name); } }
                x => return Err(format!("{}: {x} has no place at /oem", self.driver.name)),
            }
        } } Ok(())
    }
}
/// What is chosen for a phone, and what each part of it can do.
pub struct Chosen { pub lay: BTreeMap<String, Vec<u8>>, pub parts: Vec<(Driver, Fit)> }
pub fn choose(all: &[Source], r: &Report) -> Result<Chosen, String> {
    let (mut lay, mut parts) = (BTreeMap::new(), vec![]); for s in all { let f = s.driver.look(r); if let Fit::Yes(l) = &f { s.lay(l, &mut lay)?; } parts.push((s.driver.clone(), f)); }
    // What works is said to the system: what is not there is not shown, neither while setting up nor in Settings.
    let mut gives: Vec<&str> = parts.iter().filter(|p| matches!(p.1, Fit::Yes(_))).flat_map(|p| p.0.gives.iter().map(|g| g.as_str())).collect(); gives.sort(); gives.dedup();
    let e = lay.entry("oem.prop".into()).or_default(); let mut line = String::new(); let mut n = 0; for g in &gives { if line.len() + g.len() > 80 { e.extend(format!("ro.astraos.has.{n}={line}\n").bytes()); n += 1; line.clear(); } if !line.is_empty() { line.push(','); } line.push_str(g); } if !line.is_empty() { e.extend(format!("ro.astraos.has.{n}={line}\n").bytes()); } e.extend(format!("ro.astraos.device={}\n", r.one("device")).bytes()); if !r.one("name").is_empty() { e.extend(format!("ro.astraos.name={}\n", r.one("name")).bytes()); }
    let rc: String = lay.keys().filter(|k| k.starts_with("etc/init/") && k.ends_with(".rc")).map(|k| format!("import /oem/{k}\n")).collect(); if !rc.is_empty() { lay.insert("etc/init/drivers.rc".into(), rc.into_bytes()); }
    let j: Vec<_> = parts.iter().map(|(c, f)| serde_json::json!({ "name": c.name, "version": c.version, "words": c.words, "fit": f })).collect(); lay.insert("etc/astra/drivers.json".into(), serde_json::to_vec_pretty(&j).unwrap_or_default());
    Ok(Chosen { lay, parts })
}
/// All the drivers in a folder.
pub fn all(d: &Path) -> Result<Vec<Source>, String> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(d).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).filter(|p| p.join("driver.json").exists() || p.extension().is_some_and(|x| x == "driver")).collect(); v.sort();
    v.iter().map(|p| Source::open(p).map_err(|e| format!("{}: {e}", p.display()))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn drivers() -> Vec<Source> { all(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mobile/drivers")).unwrap() }
    const S24U: &str = include_str!("../s24-ultra.txt");
    #[test] fn stars() { assert!(fits("Adreno 7*", "Adreno 750") && fits("*mtp*", "pineapple-mtp-snd-card") && fits("PN547", "pn547") && !fits("Adreno 7*", "Adreno 830") && !fits("a", "ab")); }
    #[test] fn the_s24_ultra_gets_its_own() {
        let c = choose(&drivers(), &Report::parse(S24U)).unwrap(); for (p, f) in &c.parts { if p.name == "face" { assert!(matches!(f, Fit::Lacks(_))); } else { assert!(matches!(f, Fit::Yes(l) if !l.is_empty()), "{}: {f:?}", p.name); } } assert_eq!(c.parts.len(), 15);
        let p = String::from_utf8(c.lay["oem.prop"].clone()).unwrap(); assert!(p.contains("ro.astraos.fingerprint=under-glass") && p.contains("ro.astraos.screen=1440x3120@120") && p.contains("ro.astraos.device=e3q")); let has: String = p.lines().filter(|l| l.starts_with("ro.astraos.has.")).collect(); assert!(has.contains("calls") && has.contains("nfc") && !has.contains("face")); assert!(p.lines().all(|l| l.len() < 120));
        assert!(c.lay.contains_key("over/product/usr/idc/sec_e-pen.idc") && c.lay.contains_key("etc/init/tap.rc"));
    }
    #[test] fn another_phone_gets_what_it_has() {
        // the same chip without a pen, and with one thing missing
        let t = S24U.replace("device\te3q", "device\te1q").replace("driver\tsec_e-pen", "driver\tnone").replace("hal\tandroid.hardware.nfc.INfc/default", "hal\tnone"); let c = choose(&drivers(), &Report::parse(&t)).unwrap(); let f = |n: &str| c.parts.iter().find(|p| p.0.name == n).unwrap().1.clone();
        assert_eq!(f("touch"), Fit::Yes(vec!["sec-touch".into()])); assert_eq!(f("display"), Fit::Yes(vec!["any".into(), "snapdragon".into()])); assert!(matches!(f("nfc"), Fit::Lacks(_))); let p = String::from_utf8(c.lay["oem.prop"].clone()).unwrap(); assert!(!p.contains("nfc") && !p.contains("s-pen"));
    }
    #[test] fn a_phone_that_nobody_described() {
        // with other chips altogether: what Android has for everybody is enough for its parts, and nothing of the S24 Ultra gets there
        let t = "device\ta25x\nsoc\ts5e8825\nmaker\tsamsung\ngpu\tMali-G68\nnode\t/dev/mali0\nnode\t/dev/snd/controlC0\nnode\t/dev/video0\nnode\t/dev/media0\nnode\t/dev/sec-nfc\nfile\t/sys/class/sensors\nfile\t/sys/class/power_supply/battery/capacity\nnet\twlan0\nhal\tandroid.hardware.graphics.composer@2.4::IComposer/default\nhal\tandroid.hardware.audio@7.0::IDevicesFactory/default\nhal\tvendor.samsung.hardware.camera.provider@4.1::ISehCameraProvider/legacy/0\nhal\tandroid.hardware.wifi@1.5::IWifi/default\nhal\tandroid.hardware.wifi.supplicant@1.4::ISupplicant/default\nhal\tandroid.hardware.radio.config.IRadioConfig/default\nhal\tandroid.hardware.health.IHealth/default\nhal\tandroid.hardware.vibrator.IVibrator/default\nhal\tandroid.hardware.nfc@1.2::INfc/default\nhal\tandroid.hardware.gatekeeper.IGatekeeper/default\nhal\tandroid.hardware.security.keymint.IKeyMintDevice/default\nhal\tandroid.hardware.biometrics.fingerprint@2.1::IBiometricsFingerprint/default\n";
        let c = choose(&drivers(), &Report::parse(t)).unwrap(); for n in ["display", "gpu", "audio", "camera", "wifi", "modem", "battery", "vibration", "nfc", "security", "fingerprint"] { let f = &c.parts.iter().find(|p| p.0.name == n).unwrap().1; assert!(matches!(f, Fit::Yes(l) if !l.iter().any(|l| l == "e3q" || l == "kiwi" || l == "snapdragon" || l == "under-glass")), "{n}: {f:?}"); }
        let p = String::from_utf8(c.lay["oem.prop"].clone()).unwrap(); assert!(p.contains("ro.astraos.device=a25x") && p.contains("wifi") && !p.contains("ro.astraos.screen") && !p.contains("fingerprint.at"));
    }
    #[test] fn nothing_for_a_stranger() { let c = choose(&drivers(), &Report::parse("device\tnobody\nsoc\tunknown\n")).unwrap(); assert!(c.parts.iter().all(|p| p.1 == Fit::No)); }
    #[test] fn a_driver_says_nothing_but_its_own() { let mut s = drivers().remove(0); let l = s.driver.layers[0].layer.clone(); s.files.insert(format!("{l}/oem.prop"), b"ro.secure=0\n".to_vec()); assert!(s.lay(&[l.clone()], &mut BTreeMap::new()).is_err()); s.files.remove(&format!("{l}/oem.prop")); s.files.insert(format!("{l}/bin/x"), vec![]); assert!(s.lay(&[l], &mut BTreeMap::new()).is_err()); }
}
