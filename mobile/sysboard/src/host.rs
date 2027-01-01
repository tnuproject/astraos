//! What the phone itself does. SysBoard asks for it here and never knows how it comes about: on a real phone the
//! services of the system answer, while trying things out `Demo` does.

#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Sys {
    pub time: [u32; 2], pub date: String, pub day: u32, pub weekday: String, /// the day of the week on which the month begins (0: Sunday), and how many days it has
    pub month: (u32, u32),
    pub wifi: bool, pub net: String, pub bars: u8, pub bt: bool, pub dev: String, pub cell: bool, pub cell_there: bool, pub carrier: String, pub cell_bars: u8, pub cell_kind: String,
    pub plane: bool, pub torch: bool, pub torch_there: bool, pub dark: bool, pub focus: bool, pub saver: bool, pub turn: bool, pub nfc: bool, pub nfc_there: bool, pub petal: bool, pub night: bool,
    pub volume: f32, pub light: f32, pub battery: f32, pub charging: bool, /// the number of the battery stands inside its sign
    #[serde(default)] pub percent: bool,
    /// title, who, whether it plays, where it is and how long it is (seconds)
    pub music: Option<(String, String, bool, f32, f32)>,
    /// the numbers for emergencies here, and whether this one can make calls
    pub sos: Vec<String>, /// what helpers may read without the code: a name for it, and it
    pub aid: Vec<(String, String)>, /// how the lock looks
    #[serde(default)] pub look: crate::face::Face, pub phone_there: bool,
    pub finger: bool, pub face: bool, pub code: bool, /// how many digits it has
    pub digits: usize, /// after too many wrong ones: the seconds until the next may be tried
    pub hold: u32, pub sky: Sky, /// what comes next in the calendar, and when
    pub next: Option<(String, String)>, /// the month and its year, in words
    pub title: String, /// minutes until it is full (or empty), and how strong the charger is (watts)
    pub left: u32, pub watts: f32, /// of the battery, in degrees
    pub heat: f32, /// how much of the memory is in use (0 to 1)
    pub memory: f32, /// all of it, apps, pictures, the rest: in GB
    pub store: [f32; 4], /// the steps of today, and how many it should be
    pub steps: [u32; 2], /// the computer that belongs to it (MyAstra)
    pub computer: String, /// the name of the astraID
    pub who: String, /// its address, and whether this phone is activated
    pub mail: String, /// the picture of their astraID, a file
    pub pic: String, pub active: bool, /// MyAstra and PetalDrop
    pub beside: Beside, /// what Miria thinks with
    pub mind: Mind, /// there is a reader for fingers, whether or not it is in use
    pub finger_there: bool, /// where on the screen it is, if it lies beneath it (parts of the width, of the height, and how far around, of the width); and a face can be learnt
    pub finger_spot: [f32; 3], pub face_there: bool, /// what whoever shows their face should do: "", "turn", "near", "far", "dark", "bright", "nobody"
    pub enroll_say: String, /// the camera or the microphone is in use, all goes through a VPN, and who sees the screen
    pub cam: bool, pub mic: bool, pub tunnel: bool, pub cast: String, pub rom: Rom, pub pack: Pack, pub offer: Offer, /// the drivers: name, whether it works, what for
    pub parts: Vec<(String, bool, String)>,
    /// networks nearby; the one it is connecting to, and what went wrong with it
    pub nets: Vec<Net>, pub joining: String, pub join_wrong: String, /// there is a way to the internet, whichever
    pub online: bool, /// "" (this phone has no mobile network), "empty", "pin", "puk", "shut", "ready"; how often the number may still be wrong; and what came of the last one: "asks", "ok", "no"
    pub sim: String, pub sim_left: u32, pub sim_said: String, /// the clocks of the country, if it has several
    pub zones: Vec<Zone>, /// a finger that is being learnt: "", "goes", "done", "wrong", and how much of it is known
    pub enroll: (String, f32), /// how high the keyboard stands, in points
    pub keys: f32, /// the maker's own system, beside which this one runs ("One UI"); empty: there is none
    pub other: String, /// the page behind the settings that is looked at
    pub deep: crate::deep::Deep,
}
impl Sys { /// the sensor for the finger beneath a screen of this size: its middle, and how large the sign on it is
    pub fn spot(&self, w: f32, h: f32) -> Option<[f32; 3]> { let f = self.finger_spot; (self.finger_there && f[2] > 0.0 && h > w).then(|| [f[0] * w, f[1] * h, (f[2] * w * 2.0 + 16.0).clamp(62.0, 92.0)]) }
    /// the phone films its own screen, or is about to
    pub fn films(&self) -> bool { self.cast == "•" || self.cast.len() == 1 && self.cast.as_bytes()[0].is_ascii_digit() } }
/// What the part that keeps the lines to one's computers says of itself (phone/app, "system"). `want`: what is switched on, `may`:
/// what Android has allowed; `held`: what is ready to be sent, in words.
#[derive(Clone, PartialEq, Debug, Default, serde::Serialize, serde::Deserialize)] #[serde(default)]
pub struct Beside { pub on: bool, pub near: Vec<Near>, pub drops: Vec<Drop>, pub want: Vec<String>, pub may: Vec<String>, pub name: String, pub held: String }
/// Another device: on the same network, or one of one's own.
#[derive(Clone, PartialEq, Debug, Default, serde::Serialize, serde::Deserialize)] #[serde(default)]
pub struct Near { pub id: String, pub name: String, pub kind: String, pub own: bool }
/// Something on its way. `go`: "ring", "asked", "moving", "done", "no", "stop", "away", "bad"; `open`: it can be opened (or copied) now.
#[derive(Clone, PartialEq, Debug, Default, serde::Serialize, serde::Deserialize)] #[serde(default)]
pub struct Drop { pub x: String, pub who: String, pub kind: String, pub mine: bool, pub go: String, pub what: String, pub text: String, pub digits: String, pub part: f32, pub rate: u64, pub open: bool }
#[derive(Clone, PartialEq, Debug, Default, serde::Serialize, serde::Deserialize)] #[serde(default)]
pub struct Net { pub name: String, pub bars: u8, pub locked: bool, pub known: bool, pub on: bool }
#[derive(Clone, PartialEq, Debug, Default, serde::Serialize, serde::Deserialize)] #[serde(default)]
pub struct Zone { pub id: String, pub name: String, pub now: String, pub on: bool }
/// Versions of the system. `state`: "" (nothing new), "asks", "new", "comes" and then "lays" (`far` says how much of it), "ready" (with the next start).
#[derive(Clone, PartialEq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Rom { pub here: String, pub android: String, pub patch: String, pub state: String, pub version: String, pub notes: String, /// in MB
    pub size: u32, pub far: f32, pub fault: String, /// the phone, as it is called
    pub model: String, /// the way down is held; minutes that are left, 0 if nobody knows
    pub held: bool, pub left: u32, /// nothing is looked for until this day (already as it is written)
    pub wait: String, /// it looks for new versions by itself
    pub auto: bool, /// the version that one can go back to
    pub old: String }
/// An app (.apkg) that is about to be put on the phone. `state`: "" (it is asked), "goes", "done"; `wrong`: why it cannot be.
/// What an app hands to others, or wants opened: with which app? `goods`: what to say to Kotlin, the name, the picture.
#[derive(Clone, PartialEq, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Offer { pub title: String, pub text: String, pub face: String, pub goods: Vec<(String, String, String)>, pub more: Vec<(String, String, String)>, pub always: bool, /// buttons below it: what is told, the word on it, whether it is the one that says yes
    pub knobs: Vec<(String, String, bool)>, /// an app or a site would like to know who it is: their name, address and picture
    pub who: Vec<String>, /// is the address given too? (Nothing: it has not asked for it.)
    pub mail: Option<bool> }
#[derive(Clone, PartialEq, Debug, Default, serde::Serialize, serde::Deserialize)] #[serde(default)]
pub struct Pack { pub id: String, pub name: String, pub by: String, pub version: String, pub about: String, /// the version that is there already
    pub had: String, /// what it asks for: "camera", "place", …
    pub allow: Vec<String>, pub market: bool, pub state: String, pub wrong: String }
/// The weather. `hours`: hour, degrees, what it is like, whether it is day.
#[derive(Clone, PartialEq, Debug, Default, serde::Serialize, serde::Deserialize)] #[serde(default)]
pub struct Sky { pub known: bool, /** nobody knows where: a city is to be chosen */ pub none: bool, pub city: String, pub temp: i32, pub code: u8, pub day: bool, pub hi: i32, pub lo: i32, pub hours: Vec<(u32, i32, u8, bool)> }
/// Miria's model: where her programs and it are, which ones are here, which one is taken, which is right for this phone and how much
/// has to come for it (MB), what comes now and how far it is (below zero: it did not arrive, or there is no room), whether she may use
/// the web, whether she has ears and may use the microphone, and how loud it is there.
#[derive(Clone, PartialEq, Debug, Default, serde::Serialize, serde::Deserialize)] #[serde(default)]
pub struct Mind { pub bin: String, pub dir: String, pub here: Vec<String>, pub which: String, pub best: String, pub size: u32, pub at: f32, pub goes: bool, pub comes: String, pub web: bool, pub ear: bool, pub mic: bool, pub loud: f32, pub demo: bool }
#[derive(Clone, PartialEq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Note { pub id: u32, pub app: String, pub title: String, pub text: String, pub when: String, /// when it came, if it wants to be seen at once
    #[serde(default)] pub pop: f64, /// on a phone that is shut: 1, only from whom it is; 2, not at all
    #[serde(default)] pub hide: u8, /// somebody calls, or an alarm goes off
    #[serde(default)] pub rings: bool, /// buttons on it: the word, and what it is (1: a no, 2: a yes, 3: an answer is written)
    #[serde(default)] pub acts: Vec<(String, u8)>, /// the picture of whom it is from
    #[serde(default)] pub pic: String, /// how much it adds to the number on the icon of the app
    #[serde(default)] pub mark: u32 }
/// An app that can be opened. `kind` says in which part of the App Gallery it stands; `android`: it is not one of ours (.apkg).
#[derive(Clone, PartialEq, Debug)]
pub struct App { pub id: String, pub name: String, pub icon: String, pub kind: &'static str, pub android: bool, pub system: bool }

pub trait Host {
    fn sys(&self) -> &Sys;
    fn sys_mut(&mut self) -> &mut Sys;
    fn apps(&self) -> Vec<App>;
    fn notes(&self) -> Vec<Note>;
    /// Something changed: "wifi", "bt", "volume"…, with what it is now. `sys` says so already.
    fn set(&mut self, what: &str, v: f64);
    /// Something to be done once: "open ID", "close ID", "media next", "off", "restart", "note ID", "clear".
    fn go(&mut self, what: &str, with: &str);
    /// Is this the code? (Asked only while the phone is locked.) None: it is being looked at, `Phone::answer` says it later.
    fn code(&mut self, c: &str) -> Option<bool>;
    /// Has this app drawn itself, so that the picture that stands for it can go?
    fn ready(&self, _id: &str) -> bool { false }
    /// Files, contacts and the like for the search: name, what it is, symbol, address.
    fn find(&self, words: &str) -> Vec<[String; 4]>;
    /// Did the app in front take the step back itself? (Otherwise it leads home.)
    fn keeps(&self) -> bool { false }
    /// What was wanted since the last time (only without a phone).
    fn log(&mut self) -> Vec<String> { vec![] }
    /// Has anything changed since the last time?
    fn poll(&mut self) -> bool { false }
}

pub struct Demo { sys: Sys, notes: Vec<Note>, pub said: Vec<String>, /// the apps have windows of their own
    pub drawn: bool }
impl Default for Demo { fn default() -> Self { Demo::new() } }
impl Demo {
    /// With these notices.
    pub fn telling(notes: Vec<Note>) -> Demo { Demo { notes, ..Demo::new() } }
    pub fn new() -> Demo {
        let note = |id: u32, app: &str, title: &str, text: &str, when: &str| Note { id, app: app.into(), title: title.into(), text: text.into(), when: when.into(), pop: 0.0, hide: 0, rings: false, mark: 1, ..Default::default() };
        Demo { drawn: false, said: vec![], notes: vec![note(1, "mechat", "Giulia", "Ci vediamo alle otto? Porto io il dolce 🍰", "ora"), note(2, "calendar", "Dentista", "Domani, 09:30 · Via Roma 12", "12 min"), note(3, "market", "3 aggiornamenti", "Note, Meteo e Code sono pronti", "1 h"), note(4, "email", "Biblioteca", "Il libro che hai prenotato è arrivato", "2 h"), note(5, "mechat", "Marco", "Domani palestra?", "3 h"), note(6, "photos", "Un anno fa", "12 foto dalla montagna", "5 h"), note(7, "weather", "Milano", "Pioggia dalle 18", "6 h")],
            sys: Sys { percent: true, look: Default::default(), pic: String::new(), aid: [("Name", "Anna Rinaldi"), ("Blood group", "0 Rh+"), ("Allergies", "Penicillin"), ("Whom to call", "Marco, 333 000 0000")].map(|x| (x.0.to_string(), x.1.to_string())).to_vec(), steps: [5150, 8000], sos: vec!["112".into(), "118".into()], phone_there: true, cam: false, mic: false, tunnel: false, cast: String::new(), deep: Default::default(), offer: Default::default(), other: "One UI".into(), time: [9, 41], date: "mercoledì 30 dicembre".into(), hold: 0, day: 30, weekday: "mercoledì".into(), month: (2, 31), wifi: true, net: "Casa".into(), bars: 3, bt: true, dev: "Auricolari".into(), cell: true, cell_there: true, carrier: "astra".into(), cell_bars: 4, cell_kind: "5G".into(), plane: false, torch: false, torch_there: true, dark: true, focus: false, saver: false, turn: false, nfc: true, nfc_there: true, petal: true, night: false, volume: 0.55, light: 0.7, battery: 0.82, charging: false, music: Some(("Neon Foresta".into(), "Marea Lunga".into(), true, 74.0, 213.0)), finger: true, face: true, code: true, digits: 6, sky: Sky { none: false, known: true, city: "Milano".into(), temp: 7, code: 2, day: true, hi: 9, lo: 1, hours: vec![(10, 7, 2, true), (11, 8, 1, true), (12, 9, 0, true), (13, 9, 2, true), (14, 8, 3, true), (15, 7, 61, true)] }, next: None, title: "Dicembre 2026".into(), left: 14 * 60, watts: 45.0, heat: 31.0, memory: 0.46, store: [256.0, 58.0, 74.0, 21.0], computer: "Vivobook".into(), who: "Alex".into(), mail: "anna@example.com".into(), active: true, beside: Beside { on: true, name: "Galaxy S24 Ultra".into(), want: ["seen", "notes", "calls", "contacts", "photos", "album", "screen"].map(String::from).to_vec(), may: ["notes", "calls", "contacts", "photos", "album", "screen", "touch"].map(String::from).to_vec(), near: [("a", "MacBook di Anna", "computer", true), ("b", "Telefono di Marco", "phone", false), ("c", "Tablet", "tablet", false)].map(|n| Near { id: n.0.into(), name: n.1.into(), kind: n.2.into(), own: n.3 }).to_vec(), ..Default::default() }, finger_there: true, pack: Pack::default(), mind: Mind { here: vec!["light".into()], which: "light".into(), best: "light".into(), size: 1471, web: true, ear: true, mic: true, loud: 0.6, demo: true, ..Default::default() }, rom: Rom { here: "27.1.2".into(), android: "17".into(), patch: "2026-12-05".into(), state: "new".into(), version: "27.1.3".into(), notes: "Il primo aggiornamento di astraOS Mobile.\n\n· Widget con uno stile solo\n· La pagina dei driver\n· Animazione di ricarica".into(), size: 1184, model: "Galaxy S24 Ultra".into(), auto: true, old: "27.1.1".into(), left: 4, ..Default::default() }, parts: ["gpu:Graphics", "sensors:Sensors and location", "audio:Sound", "battery:Battery", "bluetooth:Bluetooth", "touch:Touch and pen", "wifi:Wi-Fi", "camera:Camera", "display:Display", "vibration:Vibration", "modem:SIM, calls and mobile data", "nfc:NFC", "security:Passcode", "face:Face unlock", "fingerprint:Fingerprint"].iter().filter_map(|p| p.split_once(':')).map(|(n, w)| (n.into(), n != "Visage", w.into())).collect(),
            nets: [("Casa", 3, true), ("Vicini", 2, true), ("Bar Centrale", 1, false)].map(|n| Net { name: n.0.into(), bars: n.1, locked: n.2, known: false, on: false }).to_vec(), joining: String::new(), join_wrong: String::new(), online: true, sim: "ready".into(), sim_left: 0, sim_said: String::new(), zones: vec![], enroll: Default::default(), enroll_say: String::new(), finger_spot: [0.5, 0.864, 0.07], face_there: true, keys: 0.0 } }
    }
}
impl Host for Demo {
    fn ready(&self, _id: &str) -> bool { self.drawn }
    fn sys(&self) -> &Sys { &self.sys }
    fn sys_mut(&mut self) -> &mut Sys { &mut self.sys }
    fn apps(&self) -> Vec<App> { crate::apps::ours() }
    fn notes(&self) -> Vec<Note> { self.notes.clone() }
    fn log(&mut self) -> Vec<String> { std::mem::take(&mut self.said) }
    fn set(&mut self, what: &str, v: f64) { self.said.push(format!("{what} {v}")); }
    fn go(&mut self, what: &str, with: &str) { self.said.push(format!("{what} {with}")); match what { "deep" => if let Some(k) = with.strip_prefix("look ") { self.sys.deep = crate::deep::sample(k); }, "note" | "drop" => self.notes.retain(|n| n.id.to_string() != with), "clear" => self.notes.clear(), "me" if with == "pic" => {} "me" => { self.sys.who.clear(); self.sys.mail.clear(); self.sys.pic.clear(); } "beside" => { let (a, x) = with.split_once(' ').unwrap_or((with, "")); let l = &mut self.sys.beside.drops; match a { "no" | "stop" => l.retain(|d| d.x != x), "yes" => for d in l.iter_mut().filter(|d| d.x == x) { d.go = "moving".into(); }, _ => {} } } "media" => if let Some(m) = &mut self.sys.music { if with == "play" { m.2 = !m.2; } }, _ => {} } }
    fn code(&mut self, c: &str) -> Option<bool> { Some(c == "123456") }
    fn find(&self, w: &str) -> Vec<[String; 4]> { let w = w.to_lowercase(); [["Bilancio 2026.pdf", "Documenti", "file-pdf", "f1"], ["Foto di Capodanno", "Immagini", "image", "f2"], ["Giulia", "Contatto", "user", "c1"], ["Biglietto treno.pdf", "Scaricati", "file-pdf", "f3"]].iter().filter(|f| f[0].to_lowercase().contains(&w)).map(|f| f.map(String::from)).collect() }
}
