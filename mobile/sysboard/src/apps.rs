//! The apps that come with the phone: those that have a picture of our own hand, and none besides. None of them can be taken away.
use crate::host::App;

const OURS: &[(&str, &str, &str, &str)] = &[
    ("phone", "Phone", "phone", "talk"), ("mechat", "MeChat", "mechat", "talk"), ("contacts", "Contacts", "contacts", "talk"), ("email", "Mail", "email", "talk"),
    ("browser", "Planet", "browser", "tools"), ("camera", "Camera", "camera", "pictures"), ("photos", "Photos", "photos", "pictures"), ("music", "Music", "music", "pictures"), ("videos", "Videos", "videos", "pictures"),
    ("calendar", "Calendar", "calendar", "work"), ("notes", "Notes", "notes", "work"), ("files", "Files", "filemanager", "work"),
    ("weather", "Weather", "weather", "tools"), ("clock", "Clock", "clock", "tools"), ("calculator", "Calculator", "calculator", "tools"),
    ("market", "Market", "market", "system"), ("settings", "Settings", "settings", "system"),
];
/// Those of ours that wait in the Market: here only so that they are called the same as on the side of Android.
#[cfg(test)]
const MORE: &[&str] = &["reminders", "preview", "editor", "stickies", "maps", "books", "translate", "compass", "cards", "steps", "lens", "podcasts", "tips", "voice", "chess"];
/// Ours, with their names in the language of the phone.
pub fn ours() -> Vec<App> { OURS.iter().map(|a| App { id: a.0.into(), name: tongue::t(a.1), icon: a.2.into(), kind: a.3, android: false, system: true }).collect() }
/// The parts of the App Gallery, in the order in which they stand there.
pub const KINDS: &[(&str, &str)] = &[("talk", "Social"), ("pictures", "Photos & Music"), ("work", "Productivity"), ("tools", "Utilities"), ("play", "Games"), ("android", "Other Apps"), ("system", "System")];
#[cfg(test)]
mod tests {
    /// What is shown here is what the phone has: the list on the side of Android names the same apps, and the image of the system has them.
    #[test] fn the_phone_has_them_all() {
        let at = |f: &str| std::fs::read_to_string(format!("{}/../{f}", env!("CARGO_MANIFEST_DIR"))).unwrap(); let k = at("android/app/src/main/java/it/astraos/sysboard/Apps.kt"); let all = super::OURS.iter().map(|a| a.0).chain(super::MORE.iter().copied());
        for a in all { assert!(k.contains(&format!("listOf(\"{a}\", \"it.astraos.")) || k.contains(&format!(".put(\"id\", \"{a}\")")), "{a}"); } assert_eq!(k.matches("\", \"it.astraos.").count() + k.matches("a.put(JSONObject().put(\"id\", \"").count(), super::OURS.len() + super::MORE.len());
        let p = at("apps.py"); let p = p.split("COMES = ").nth(1).unwrap().split("\".split").next().unwrap().to_string(); for a in super::OURS { let n = match a.0 { "phone" => "calls", "email" => "mail", "market" | "settings" | "mechat" => continue, x => x }; assert!(p.split(' ').any(|x| x.trim_matches('"') == n), "{n}"); } for a in super::MORE.iter().filter(|a| **a != "preview") { assert!(!p.split(' ').any(|x| x.trim_matches('"') == *a), "{a}"); }
    }
}
