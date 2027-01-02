//! An app for phones, made of the player (`mobile/player`) and the files of the app. The player is an .apk like every other; here
//! its manifest gets the names of the app and loses the permissions that it does not ask for, its picture is changed, the files are
//! laid into `assets/app`, and the whole is signed (APK Signature Scheme v2, ECDSA P-256) with a key that is made of the one that
//! signs the .apkg: who has one has both. The same app, made twice, is the same to the last byte.
mod axml;
mod sign;
mod zip;

/// What is told of the app. `code` counts up from version to version (`code("1.4.2")`).
#[derive(Default)]
pub struct App { pub id: String, pub name: String, pub version: String, /// "network", "camera", "microphone"
    pub allow: Vec<String>, /// endings of files, "mailto", "url"
    pub opens: Vec<String>, /// sites it is there for: "tiktok.com"
    pub links: Vec<String>, /// a PNG
    pub icon: Option<Vec<u8>>, pub files: Vec<(String, Vec<u8>)> }

/// What the player calls itself where an app is to have its own name (`mobile/android/player`).
const ID: &str = "it.astraos.player.id"; const LABEL: &str = "LYRA-LABEL"; const VERSION: &str = "LYRA-VERSION";
const RIGHTS: &[(&str, &str)] = &[("network", "android.permission.INTERNET"), ("camera", "android.permission.CAMERA"), ("microphone", "android.permission.RECORD_AUDIO"), ("files", "android.permission.MANAGE_EXTERNAL_STORAGE"), ("people", "android.permission.READ_CONTACTS"), ("people", "android.permission.WRITE_CONTACTS"),
    ("days", "android.permission.READ_CALENDAR"), ("days", "android.permission.WRITE_CALENDAR"), ("calls", "android.permission.READ_CALL_LOG"), ("calls", "android.permission.WRITE_CALL_LOG"), ("calls", "android.permission.CALL_PHONE"), ("calls", "android.permission.READ_PHONE_STATE"), ("place", "android.permission.ACCESS_COARSE_LOCATION"), ("where", "android.permission.ACCESS_COARSE_LOCATION"), ("where", "android.permission.ACCESS_FINE_LOCATION")];
/// The doors of the player for files and addresses of others, and which endings (the "opens" of an app) each stands for.
const DOORS: &[(&str, &[&str])] = &[("it.astraos.player.Sound", &["mp3", "flac", "ogg", "wav"]), ("it.astraos.player.Films", &["mp4", "mkv", "webm"]), ("it.astraos.player.Pictures", &["png", "jpg"]), ("it.astraos.player.Papers", &["pdf"]), ("it.astraos.player.Words", &["txt", "md"]), ("it.astraos.player.Dates", &["ics"]),
    ("it.astraos.player.Cards", &["vcf"]), ("it.astraos.player.Letters", &["mailto", "eml"]), ("it.astraos.player.Web", &["html", "url"]), ("it.astraos.player.Give", &["camera", "choose"]), ("it.astraos.player.Shots", &["camera"]), ("it.astraos.player.Eyes", &["camera"]), ("it.astraos.player.Alarms", &["alarm"]), ("it.astraos.player.Numbers", &["tel"]), ("it.astraos.player.Talk", &["tel"]), ("it.astraos.player.Sieve", &["tel"]), ("it.astraos.player.Places", &["geo"]), ("it.astraos.player.Books", &["epub"])];
/// The door for links to the sites of an app, and how many of them the player has room for.
const LINKS: &str = "it.astraos.player.Links"; const SITES: usize = 12;

/// 1.4.2 → 1004002
pub fn code(v: &str) -> u32 { let mut p = v.split(['.', '-']).map(|p| p.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse::<u32>().unwrap_or(0).min(999)); let mut n = || p.next().unwrap_or(0); (n() * 1_000_000 + n() * 1000 + n()).max(1) }
/// Android wants two parts at least, and a letter at the beginning of each.
pub fn fits(id: &str) -> bool { id.contains('.') && id.len() < 200 && id.split('.').all(|p| p.starts_with(|c: char| c.is_ascii_alphabetic()) && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')) }

/// `bin/android-aarch64/NAME` → what Android calls this kind of processor, and NAME.
pub fn program(n: &str) -> Option<(&'static str, &str)> { let (a, p) = n.strip_prefix("bin/android-")?.split_once('/')?; let abi = match a { "aarch64" => "arm64-v8a", "x86_64" => "x86_64", _ => return None }; (!p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))).then_some((abi, p)) }

/// The app as Android takes it. `seed`: the key of whoever makes it.
pub fn make(player: &[u8], app: &App, seed: &[u8; 32]) -> Result<Vec<u8>, String> { of(player, app, seed, [ID, LABEL, VERSION]) }
fn of(player: &[u8], app: &App, seed: &[u8; 32], says: [&str; 3]) -> Result<Vec<u8>, String> {
    if !fits(&app.id) { return Err(format!("“{}” is not a name for phones: it looks like app.name, and every part begins with a letter", app.id)); }
    let mut z = zip::read(player)?; let m = z.iter_mut().find(|e| e.name == "AndroidManifest.xml").ok_or("the player has no manifest")?;
    let gone: Vec<&str> = RIGHTS.iter().filter(|r| !RIGHTS.iter().any(|x| x.1 == r.1 && app.allow.iter().any(|a| a == x.0))).map(|r| r.1).chain(DOORS.iter().filter(|d| !d.1.iter().any(|x| app.opens.iter().any(|o| o == x))).map(|d| d.0)).chain(app.links.is_empty().then_some(LINKS)).collect();
    // (Android looks only at the name of the site; the app itself sees the rest. What is not needed leads to no site there is.)
    let mut sites: Vec<String> = vec![]; for l in &app.links { let h = l.split('/').next().unwrap_or("").to_string(); if !sites.contains(&h) { sites.push(h); } } if sites.len() > SITES { return Err(format!("an app can be there for {SITES} sites, not more")); }
    let sites: Vec<[String; 4]> = (0..SITES).map(|i| { let n = format!("link-{:02}.lyra", i + 1); let h = sites.get(i).cloned().unwrap_or(format!("{}.invalid", i + 1)); [format!("*.{n}"), format!("*.{h}"), n, h] }).collect();
    let door = |i: &str| format!("{i}.door"); let (from, to) = (door(says[0]), door(&app.id)); let mut words: Vec<(&str, &str)> = vec![(says[0], &app.id), (&from, &to), (says[1], &app.name), (says[2], &app.version)];
    if !app.links.is_empty() { for s in &sites { words.push((&s[0], &s[1])); words.push((&s[2], &s[3])); } } let x = axml::dress(&m.whole()?, &words, code(&app.version), &gone)?; *m = zip::Entry::new("AndroidManifest.xml", &x, true);
    if let Some(i) = &app.icon { let mut had = false; for e in &mut z { if e.name.starts_with("res/") && e.name.ends_with(".png") { let n = e.name.clone(); *e = zip::Entry::new(&n, i, false); had = true; } } if !had { return Err("the player has no picture".into()); } }
    z.retain(|e| !e.name.starts_with("META-INF/") && !e.name.starts_with("assets/app/")); for (n, b) in &app.files { if n.starts_with('/') || n.split('/').any(|p| p == ".." || p.is_empty()) { return Err(format!("{n}: this name cannot be in an app")); }
        // (a program of the app: Android starts only what lies among the libraries; beside the app stays its name)
        if let Some((abi, p)) = program(n) { z.push(zip::Entry::new(&format!("lib/{abi}/lib{p}.so"), b, false)); z.push(zip::Entry::new(&format!("assets/app/{n}"), &[], false)); } else { z.push(zip::Entry::new(&format!("assets/app/{n}"), b, true)); } }
    let (body, dir, end) = zip::write(&z); sign::sign(body, dir, end, seed)
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn programs() { assert_eq!(program("bin/android-aarch64/telegram-engine"), Some(("arm64-v8a", "telegram-engine"))); assert_eq!(program("bin/linux-aarch64/x"), None); assert_eq!(program("bin/android-aarch64/a/b"), None); assert_eq!(program("bin/android-mips/x"), None); }
    #[test] fn names_and_numbers() { assert_eq!(code("1.4.2"), 1_004_002); assert_eq!(code("27.0"), 27_000_000); assert_eq!(code(""), 1); assert!(fits("app.todo") && fits("it.my_app.x2")); assert!(!fits("todo") && !fits("app.2048") && !fits("app..x") && !fits("app.più")); }
    /// With a player at hand (APK_PLAYER; or another app, and what that one says: APK_SAYS=id|label|version) the whole way is gone; `apksigner verify` says the rest.
    #[test] fn a_whole_app() {
        let Ok(p) = std::env::var("APK_PLAYER") else { return }; let b = std::fs::read(p).unwrap(); let a = App { id: "app.prova_mia".into(), name: "La mia 🚀 prova".into(), version: "1.4.2".into(), allow: vec!["network".into()], opens: vec!["mp3".into()], links: vec!["tiktok.com".into(), "discord.com/channels".into()], icon: None, files: vec![("app.json".into(), b"{}".to_vec()), ("src/main.lyra".into(), b"app \"X\"\n".repeat(400))] };
        let w = std::env::var("APK_SAYS").unwrap_or(format!("{ID}|{LABEL}|{VERSION}")); let w: Vec<&str> = w.split('|').collect(); let o = of(&b, &a, &[7; 32], [w[0], w[1], w[2]]).unwrap(); assert_eq!(o, of(&b, &a, &[7; 32], [w[0], w[1], w[2]]).unwrap()); let z = zip::read(&o).unwrap(); assert_eq!(z.iter().find(|e| e.name == "assets/app/src/main.lyra").unwrap().whole().unwrap().len(), 3200); if let Ok(t) = std::env::var("APK_OUT") { std::fs::write(t, o).unwrap(); }
    }
}
