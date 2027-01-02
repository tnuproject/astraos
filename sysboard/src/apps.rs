//! Which programs there are.
use std::path::{Path, PathBuf};

#[derive(Clone, PartialEq, Debug, Default)]
pub struct App { pub id: String, pub name: String, pub icon: String, pub path: PathBuf, pub cat: String, pub words: String, /// not one of ours: a command to run
    pub exec: String, pub hidden: bool, pub system: bool, pub developer: bool, pub opens: Vec<String>, /// the sites it is there for
    pub links: Vec<String>, pub term: bool, pub wm: String, /// the person put it into Applications
    pub linked: bool, pub version: String, /// it asks for the stronger graphics card
    pub strong: bool, /// what else it can be started for (a new window, a private one): the name and the command
    pub acts: Vec<(String, String)> }
#[derive(Default)]
pub struct Apps { pub all: Vec<App>, /// pictures that somebody gave to some
    pub own: std::collections::BTreeMap<String, String>, /// running, but not installed
    pub guests: Vec<App>, /// tools of Linux, only shown to developers
    rest: Vec<App>, stamp: Vec<Option<std::time::SystemTime>> }

fn dirs() -> Vec<PathBuf> { let mut v = vec![PathBuf::from("/System/Applications"), crate::conf::home().join("Applications")]; if let Some(d) = std::env::var_os("ASTRA_APPS") { v = vec![d.into()]; } v }
fn desktops() -> Vec<PathBuf> { let h = crate::conf::home(); vec!["/var/tpkg/share/applications".into(), "/usr/local/share/applications".into(), "/usr/share/applications".into(), "/var/lib/flatpak/exports/share/applications".into(), h.join(".local/share/flatpak/exports/share/applications"), h.join(".local/share/applications")] }

impl Apps {
    /// Look again if a folder has changed. true: something is new.
    pub fn refresh(&mut self, developer: bool, lang: &str) -> bool {
        let all: Vec<PathBuf> = dirs().into_iter().chain(desktops()).collect(); let stamp: Vec<_> = all.iter().map(|d| std::fs::metadata(d).and_then(|m| m.modified()).ok()).chain([Some(std::time::UNIX_EPOCH + std::time::Duration::from_secs(developer as u64))]).collect(); if stamp == self.stamp { return false; } self.stamp = stamp;
        let mut v: Vec<App> = vec![];
        for d in dirs() { let system = d.starts_with("/System") || std::env::var_os("ASTRA_APPS").is_some(); for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if p.extension().is_some_and(|x| x == "apkg") { if let Some(a) = ours(&p, lang, system) { if !v.iter().any(|o| o.id == a.id) { v.push(a); } } } } }
        // a program of the system that has a place in Applications came through the Market
        let linked: Vec<PathBuf> = std::fs::read_dir(crate::conf::home().join("Applications")).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "desktop")).filter_map(|e| std::fs::read_link(e.path()).ok()).collect();
        for d in desktops() { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if p.extension().is_some_and(|x| x == "desktop") && !engine(&p) { if let Some(mut a) = desktop(&p, lang) { if linked.contains(&p) { a.developer = false; a.linked = true; } if !v.iter().any(|o| o.id == a.id) { v.push(a); } } } } }
        // (what the person added themself lies somewhere else, and is only known from there)
        for p in &linked { if let Some(mut a) = desktop(p, lang) { a.developer = false; a.linked = true; if !v.iter().any(|o| o.id == a.id) { v.push(a); } } }
        (v, self.rest) = v.into_iter().partition(|a| developer || !a.developer && (a.system || a.exec.is_empty() || a.linked || a.path.to_string_lossy().contains("flatpak"))); v.sort_by_key(|a| a.name.to_lowercase()); for a in &mut v { if let Some(p) = self.own.get(&a.id).filter(|p| Path::new(p).is_file()) { a.icon = format!("shape:{p}"); } } gfx::assets::warm(v.iter().filter(|a| !a.hidden).map(|a| a.icon.clone()).collect(), 256.0); self.all = v; true
    }
    pub fn get(&self, id: &str) -> Option<&App> { self.all.iter().chain(&self.guests).find(|a| a.id == id) }
    pub fn guest(&mut self, id: &str, mut name: String, mut icon: String) {
        // (a tool that is not among the apps still has a name and a picture of its own)
        let l = id.to_lowercase(); if let Some(r) = self.rest.iter().find(|a| a.id.to_lowercase() == l || a.wm.to_lowercase() == l || a.id.rsplit('.').next().is_some_and(|x| x.to_lowercase() == l)) { if icon.is_empty() { icon = r.icon.clone(); } if name.is_empty() || name == id { name = r.name.clone(); } }
        if name.is_empty() { name = written(id).unwrap_or_else(|| plain(id)); } self.guests.retain(|g| g.id != id); self.guests.push(App { id: id.into(), name: if name.is_empty() { crate::lang::cap(id) } else { name }, icon: if icon.is_empty() { "app".into() } else { icon }, hidden: true, ..Default::default() }); }
    /// Look at all of them again the next time.
    pub fn forget(&mut self) { self.stamp.clear(); }
    /// The program a window belongs to, from the name it gives itself.
    pub fn by_wm(&self, n: &str) -> String {
        let l = n.to_lowercase(); if l.is_empty() { return l; } if matches!(l.as_str(), "planet" | "org.mozilla.browser") { return "browser".into(); } if self.get(n).is_some() { return n.into(); } let last = |s: &str| s.rsplit('.').next().unwrap_or(s).to_lowercase();
        self.all.iter().find(|a| !a.exec.is_empty() && (a.id.to_lowercase() == l || a.wm.to_lowercase() == l)).or_else(|| self.all.iter().find(|a| !a.exec.is_empty() && last(&a.id) == last(&l)))
            // (Firefox beside our browser has a name of its own; without one, this is the engine of ours, started by its command)
            .map_or(if l == "firefox" { "browser".into() } else { n.into() }, |a| a.id.clone())
    }
    /// The app for a kind of file or address: the chosen one if it is still here,
    /// else ours, else another one that can.
    pub fn opens(&self, kind: &str, chosen: Option<&str>) -> Option<&str> {
        if let Some(a) = chosen.and_then(|c| self.all.iter().find(|a| a.id == c)) { return Some(&a.id); } let can = |a: &&App| a.opens.iter().any(|o| o == kind || kind == "http" && o == "url");
        self.all.iter().filter(can).min_by_key(|a| !a.system).map(|a| a.id.as_str())
    }
    /// The app that is there for the site of this address, if one is.
    pub fn leads(&self, url: &str) -> Option<&str> { self.all.iter().filter_map(|a| Some((apkg::leads(&a.links, url)?, a))).max_by_key(|x| x.0).map(|x| x.1.id.as_str()) }
    pub fn icon(&self, id: &str) -> String { self.get(id).map_or("app".into(), |a| a.icon.clone()) }
    pub fn name(&self, id: &str) -> String { self.get(id).map_or_else(|| plain(id), |a| a.name.clone()) }
}
/// What our own programs are driven by is no program for people: the browser is
/// Firefox inside, the player has its films from mpv.
fn engine(p: &Path) -> bool { let n = p.file_stem().and_then(|s| s.to_str()); if n == Some("firefox") { return p.starts_with("/usr/share/applications") && !Path::new("/usr/bin/dpkg").exists(); } p.starts_with("/usr/share/applications") && matches!(n, Some("firefox-esr" | "mpv" | "umpv" | "lstopo" | "qv4l2" | "qvidcap" | "freetnu-tpkg" | "org.freedesktop.Xwayland" | "xdg-desktop-portal-gtk" | "astra-open") | Some("python3" | "python3.13" | "python3.14")) }
fn ours(p: &Path, lang: &str, system: bool) -> Option<App> {
    let a = apkg::Apkg::open(p).ok()?; let m = &a.manifest; if m.phone() { return None; } let name = m.names.get(lang).or(m.names.get(lang.split('-').next().unwrap_or(lang))).or(m.names.get("en")).cloned().unwrap_or(m.name.clone());
    Some(App { id: m.id.clone(), name, icon: a.icon_file().map(|f| if system { f } else { format!("shape:{f}") }).unwrap_or_else(|| m.icon.clone()), path: p.into(), cat: apkg::kind(&m.category).into(), words: m.words.join(" "), exec: if system { m.run.clone() } else { String::new() }, hidden: m.hidden, system, developer: m.developer, opens: m.opens.clone(), links: m.links.clone(), version: m.version.clone(), ..Default::default() })
}
fn desktop(p: &Path, lang: &str) -> Option<App> {
    let t = std::fs::read_to_string(p).ok()?; let sec = t.split("\n[").next()?; let g = |k: &str| sec.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('=')).map(|s| s.trim().to_string());
    if g("NoDisplay").as_deref() == Some("true") || g("Hidden").as_deref() == Some("true") || g("Type").as_deref() != Some("Application") { return None; }
    // (its entry is here, but not the program: a package that lies about after it was removed)
    if g("TryExec").is_some_and(|x| !x.is_empty() && if x.starts_with('/') { !Path::new(&x).exists() } else { !std::env::var("PATH").unwrap_or_default().split(':').any(|d| Path::new(d).join(&x).exists()) }) { return None; }
    if g("Exec").is_some_and(|x| { let w = x.trim_start_matches('"').split([' ', '"']).next().unwrap_or("").to_string(); w.starts_with('/') && !Path::new(&w).exists() }) { return None; }
    let icon = icon_file(&g("Icon").unwrap_or_default()); let icon = if icon == "app" { icon } else { format!("plate:{icon}") }; let c = g("Categories").unwrap_or_default(); let cat = [("Game", "games"), ("Graphics", "create"), ("AudioVideo", "media"), ("Office", "work"), ("Network", "internet"), ("Development", "develop"), ("Education", "learn")].iter().find(|x| c.contains(x.0)).map_or("tools", |x| x.1);
    Some(App { id: p.file_stem()?.to_string_lossy().into(), name: g(&format!("Name[{lang}]")).or(g("Name"))?, icon, path: p.into(), cat: cat.into(), words: g("Keywords").unwrap_or_default(), exec: g("Exec")?, opens: kinds(&g("MimeType").unwrap_or_default()), developer: g("Terminal").as_deref() == Some("true"), term: g("Terminal").as_deref() == Some("true"), wm: g("StartupWMClass").unwrap_or_default(), strong: g("PrefersNonDefaultGPU").as_deref() == Some("true"), acts: acts(&t, lang), ..Default::default() })
}
/// The "Desktop Action" parts of an entry, in the order in which "Actions" names them.
fn acts(t: &str, lang: &str) -> Vec<(String, String)> {
    let mut v = vec![]; let get = |s: &str, k: &str| s.lines().find_map(|l| l.strip_prefix(k)?.trim_start().strip_prefix('=')).map(|x| x.trim().to_string()); let Some(names) = get(t.split("\n[").next().unwrap_or(""), "Actions") else { return v };
    for n in names.split(';').map(str::trim).filter(|n| !n.is_empty()).take(8) { let Some(s) = t.split("\n[").skip(1).find(|s| s.strip_prefix("Desktop Action ").and_then(|r| r.split(']').next()) == Some(n)) else { continue }; if let (Some(a), Some(x)) = (get(s, &format!("Name[{lang}]")).or_else(|| get(s, "Name")), get(s, "Exec")) { if !x.is_empty() { v.push((a, x)); } } } v
}
#[test] fn what_else_a_program_can_do() {
    let t = "[Desktop Entry]\nName=Fire\nExec=fire %u\nActions=new-window;private;gone;\n\n[Desktop Action private]\nName=New Private Window\nExec=fire --private-window %u\n\n[Desktop Action new-window]\nName=New Window\nName[it]=Nuova finestra\nExec=fire --new-window %u\n";
    assert_eq!(acts(t, "it"), [("Nuova finestra", "fire --new-window %u"), ("New Private Window", "fire --private-window %u")].map(|x| (x.0.to_string(), x.1.to_string()))); assert!(acts("[Desktop Entry]\nName=A\n", "it").is_empty());
}
/// What a program of Linux opens: the kinds as it names them, and the endings of
/// files that go with those, as our own apps say it. "http": it shows the web.
fn kinds(mime: &str) -> Vec<String> {
    let mut v: Vec<String> = mime.split(';').filter(|m| !m.is_empty()).map(Into::into).collect();
    let more: Vec<&str> = v.iter().flat_map(|m| match m.as_str() {
        "x-scheme-handler/http" | "x-scheme-handler/https" => &["http"][..], "x-scheme-handler/mailto" => &["mailto"], "text/html" => &["html", "htm"], "application/xhtml+xml" => &["xhtml"],
        "image/png" => &["png"], "image/jpeg" => &["jpg", "jpeg"], "image/webp" => &["webp"], "image/gif" => &["gif"], "image/bmp" => &["bmp"], "image/svg+xml" => &["svg"], "image/heif" | "image/heic" => &["heic"], "image/tiff" => &["tiff", "tif"], "application/pdf" => &["pdf"],
        "audio/mpeg" | "audio/mp3" => &["mp3"], "audio/flac" | "audio/x-flac" => &["flac"], "audio/ogg" | "audio/x-vorbis+ogg" => &["ogg"], "audio/mp4" | "audio/x-m4a" => &["m4a"], "audio/wav" | "audio/x-wav" | "audio/vnd.wave" => &["wav"],
        "video/mp4" => &["mp4"], "video/x-matroska" => &["mkv"], "video/webm" => &["webm"], "video/quicktime" => &["mov"], "video/x-msvideo" | "video/avi" => &["avi"], "text/plain" => &["txt"], "text/markdown" => &["md"], "text/csv" => &["csv"], "text/calendar" => &["ics"],
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document" => &["docx"], "application/msword" => &["doc"], "application/vnd.oasis.opendocument.text" => &["odt"], "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" => &["xlsx"], "application/vnd.oasis.opendocument.spreadsheet" => &["ods"], "application/vnd.openxmlformats-officedocument.presentationml.presentation" => &["pptx"], "application/vnd.oasis.opendocument.presentation" => &["odp"], _ => &[] }.iter().copied()).collect();
    for m in more { if !v.iter().any(|x| x == m) { v.push(m.into()); } } v
}
#[test] fn two_browsers() {
    let f = App { id: "org.mozilla.firefox".into(), exec: "flatpak run org.mozilla.firefox".into(), opens: kinds("text/html;x-scheme-handler/http;x-scheme-handler/https;"), ..Default::default() }; let p = App { id: "browser".into(), system: true, opens: vec!["html".into(), "url".into()], ..Default::default() };
    assert!(f.opens.iter().filter(|o| *o == "http").count() == 1 && f.opens.contains(&"htm".into())); let mut a = Apps::default(); a.all = vec![p.clone()];
    assert_eq!(a.by_wm("planet"), "browser"); assert_eq!(a.by_wm("firefox"), "browser"); a.all.push(f); for n in ["firefox", "org.mozilla.firefox"] { assert_eq!(a.by_wm(n), "org.mozilla.firefox"); } assert_eq!(a.by_wm("planet"), "browser");
    assert_eq!(a.opens("html", None), Some("browser")); assert_eq!(a.opens("html", Some("org.mozilla.firefox")), Some("org.mozilla.firefox")); assert_eq!(a.opens("http", Some("gone")), Some("browser")); assert_eq!(a.opens("zip", None), None);
}
fn icon_file(n: &str) -> String {
    if n.starts_with('/') { return n.into(); } let h = crate::conf::home().join(".local/share/flatpak/exports/share/icons"); let roots = [h, crate::conf::home().join(".local/share/icons"), "/var/lib/flatpak/exports/share/icons".into(), "/usr/share/icons".into(), "/var/tpkg/share/icons".into()];
    for r in &roots { for s in ["512x512", "256x256", "192x192", "128x128", "96x96", "64x64", "48x48", "32x32"] { let p = r.join(format!("hicolor/{s}/apps/{n}.png")); if p.exists() { return p.display().to_string(); } } let p = r.join(format!("hicolor/scalable/apps/{n}.svg")); if p.exists() { return p.display().to_string(); } } let p = format!("/usr/share/pixmaps/{n}.png"); if Path::new(&p).exists() { p } else { "app".into() }
}
/// What the starter of a program says it is called, also when it is not in our list (yet).
fn written(id: &str) -> Option<String> {
    if id.contains('/') { return None; } let h = crate::conf::home(); let l = [h.join(".local/share/flatpak/exports/share/applications"), "/var/lib/flatpak/exports/share/applications".into(), h.join(".local/share/applications"), "/usr/share/applications".into()]; let t = l.iter().find_map(|d| std::fs::read_to_string(d.join(format!("{id}.desktop"))).ok())?;
    let lang = crate::lang::which(); let get = |k: &str| t.lines().take_while(|l| !l.starts_with("[Desktop Action")).find_map(|l| l.strip_prefix(k)?.strip_prefix('=')).map(|n| n.trim().to_string()); get(&format!("Name[{lang}]")).or_else(|| get("Name")).filter(|n| !n.is_empty())
}
/// "com.example.PhotoEditor" is a "Photo Editor" for people.
fn plain(id: &str) -> String {
    let p: Vec<&str> = id.split('.').collect(); if p.len() < 3 || p.iter().any(|x| x.is_empty()) { return crate::lang::cap(id); } let mut n = p[p.len() - 1]; if matches!(n.to_lowercase().as_str(), "desktop" | "app" | "client" | "devel" | "beta") { n = p[p.len() - 2]; }
    let mut o = String::new(); let mut low = false; for c in n.chars() { if c.is_uppercase() && low { o.push(' '); } low = c.is_lowercase(); o.push(if matches!(c, '_' | '-') { ' ' } else { c }); } crate::lang::cap(&o)
}
#[test] fn names_for_people() { assert_eq!([plain("com.example.PhotoEditor"), plain("org.signal.Signal"), plain("us.zoom.Zoom"), plain("com.spotify.Client"), plain("foot"), plain("io.github.some_tool")].map(String::from), ["Photo Editor", "Signal", "Zoom", "Spotify", "Foot", "Some tool"]); }
