//! The apps that come with the phone. None of them can be taken away.
use crate::host::App;

const OURS: &[(&str, &str, &str, &str)] = &[
    ("phone", "Phone", "phone", "talk"), ("mechat", "MeChat", "mechat", "talk"), ("contacts", "Contacts", "contacts", "talk"), ("email", "Mail", "email", "talk"),
    ("browser", "Planet", "browser", "tools"), ("camera", "Camera", "camera", "pictures"), ("photos", "Photos", "photos", "pictures"), ("music", "Music", "music", "pictures"), ("videos", "Videos", "videos", "pictures"),
    ("calendar", "Calendar", "calendar", "work"), ("notes", "Notes", "notes", "work"), ("reminders", "Reminders", "reminders", "work"), ("files", "Files", "filemanager", "work"), ("books", "Books", "books", "work"), ("preview", "Preview", "preview", "work"), ("editor", "Text Editor", "editor", "work"), ("stickies", "Stickies", "stickies", "work"),
    ("weather", "Weather", "weather", "tools"), ("clock", "Clock", "clock", "tools"), ("maps", "Maps", "maps", "tools"), ("calculator", "Calculator", "calculator", "tools"), ("translate", "Translate", "translate", "tools"), ("compass", "Compass", "compass", "tools"), ("tips", "Tips", "tips", "tools"), ("voice", "Voice Memos", "voice", "tools"),
    ("market", "Market", "market", "system"), ("settings", "Settings", "settings", "system"), ("miria", "Miria", "miria", "system"), ("chess", "Chess", "chess", "play"),
];
/// Ours, with their names in the language of the phone.
pub fn ours() -> Vec<App> { OURS.iter().map(|a| App { id: a.0.into(), name: tongue::t(a.1), icon: a.2.into(), kind: a.3, android: false, system: true }).collect() }
/// The parts of the App Gallery, in the order in which they stand there.
pub const KINDS: &[(&str, &str)] = &[("talk", "Social"), ("pictures", "Photos & Music"), ("work", "Productivity"), ("tools", "Utilities"), ("play", "Games"), ("android", "Other Apps"), ("system", "System")];
