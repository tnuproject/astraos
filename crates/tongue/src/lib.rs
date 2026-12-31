//! The words of the system in the user's language. In the code they are
//! written in English; `assets/lang/it.txt` and its sisters say what they are
//! elsewhere ("English = Italiano", one for each line).
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, RwLock};

static WORDS: RwLock<Option<(String, HashMap<String, String>)>> = RwLock::new(None);
/// "es-419" is "es", and what is said otherwise there.
fn base(l: &str) -> &str { l.split_once('-').map_or(l, |x| x.0) }
pub fn table(lang: &str) -> HashMap<String, String> { let mut m = if base(lang) != lang { table(base(lang)) } else { HashMap::new() }; if let Some(t) = gfx::assets::read(&format!("lang/{lang}.txt")).and_then(|b| std::str::from_utf8(b).ok()) { for l in t.lines() { if let Some((a, b)) = l.split_once(" = ") { m.insert(a.trim().to_string(), b.trim().replace("\\n", "\n")); } } } m }
pub fn set(lang: &str) { gfx::signs_of(lang); if WORDS.read().unwrap().as_ref().is_some_and(|w| w.0 == lang) { return; } *WORDS.write().unwrap() = Some((lang.into(), table(lang))); }
type Words = Arc<HashMap<String, String>>;
thread_local! { static OTHER: RefCell<Option<(String, Words)>> = const { RefCell::new(None) }; }
/// What `f` says is said in another language than that of the system: who talks
/// with Miria may talk in any.
pub fn within<R>(lang: &str, f: impl FnOnce() -> R) -> R {
    static READ: Mutex<Option<HashMap<String, Words>>> = Mutex::new(None);
    let w = READ.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).entry(lang.into()).or_insert_with(|| Arc::new(table(lang))).clone();
    struct Back(Option<(String, Words)>); impl Drop for Back { fn drop(&mut self) { let b = self.0.take(); OTHER.with(|o| *o.borrow_mut() = b); } }
    let _back = Back(OTHER.with(|o| o.borrow_mut().replace((lang.into(), w)))); f()
}
pub fn t(s: &str) -> String { if let Some(x) = OTHER.with(|o| o.borrow().as_ref().map(|w| w.1.get(s).cloned().unwrap_or_else(|| s.replace("\\n", "\n")))) { return x; } WORDS.read().unwrap().as_ref().and_then(|w| w.1.get(s).cloned()).unwrap_or_else(|| s.replace("\\n", "\n")) }
/// With something put in place of `{}`.
pub fn tf(s: &str, a: &str) -> String { t(s).replacen("{}", a, 1) }
/// "1.5 GB" as it is written in the language: with a comma, but in English.
pub fn dec(s: &str) -> String { if matches!(now().as_str(), "en" | "ja" | "ko" | "zh" | "es-419") { s.into() } else { s.replace('.', ",") } }
pub const LANGS: [(&str, &str, &str); 14] = [("en", "English", "Hello"), ("it", "Italiano", "Ciao"), ("es", "Español", "Hola"), ("fr", "Français", "Bonjour"), ("de", "Deutsch", "Hallo"), ("pt", "Português", "Olá"), ("es-419", "Español (Latinoamérica)", "Hola"), ("pl", "Polski", "Cześć"), ("tr", "Türkçe", "Merhaba"), ("ru", "Русский", "Привет"), ("uk", "Українська", "Привіт"), ("ja", "日本語", "こんにちは"), ("ko", "한국어", "안녕하세요"), ("zh", "简体中文", "你好")];
const DAYS: [(&str, [&str; 7]); 13] = [("it", ["domenica", "lunedì", "martedì", "mercoledì", "giovedì", "venerdì", "sabato"]), ("en", ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"]), ("es", ["domingo", "lunes", "martes", "miércoles", "jueves", "viernes", "sábado"]), ("fr", ["dimanche", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi"]), ("de", ["Sonntag", "Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag"]), ("pt", ["domingo", "segunda", "terça", "quarta", "quinta", "sexta", "sábado"]), ("pl", ["niedziela", "poniedziałek", "wtorek", "środa", "czwartek", "piątek", "sobota"]), ("tr", ["Pazar", "Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi"]), ("ru", ["воскресенье", "понедельник", "вторник", "среда", "четверг", "пятница", "суббота"]), ("uk", ["неділя", "понеділок", "вівторок", "середа", "четвер", "п’ятниця", "субота"]), ("ja", ["日曜日", "月曜日", "火曜日", "水曜日", "木曜日", "金曜日", "土曜日"]), ("ko", ["일요일", "월요일", "화요일", "수요일", "목요일", "금요일", "토요일"]), ("zh", ["星期日", "星期一", "星期二", "星期三", "星期四", "星期五", "星期六"])];
const MONTHS: [(&str, [&str; 12]); 13] = [("it", ["gennaio", "febbraio", "marzo", "aprile", "maggio", "giugno", "luglio", "agosto", "settembre", "ottobre", "novembre", "dicembre"]), ("en", ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]), ("es", ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"]), ("fr", ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"]), ("de", ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"]), ("pt", ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"]), ("pl", ["styczeń", "luty", "marzec", "kwiecień", "maj", "czerwiec", "lipiec", "sierpień", "wrzesień", "październik", "listopad", "grudzień"]), ("tr", ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"]), ("ru", ["январь", "февраль", "март", "апрель", "май", "июнь", "июль", "август", "сентябрь", "октябрь", "ноябрь", "декабрь"]), ("uk", ["січень", "лютий", "березень", "квітень", "травень", "червень", "липень", "серпень", "вересень", "жовтень", "листопад", "грудень"]), ("ja", ["1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月"]), ("ko", ["1월", "2월", "3월", "4월", "5월", "6월", "7월", "8월", "9월", "10월", "11월", "12월"]), ("zh", ["1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月"])];
fn now() -> String { if let Some(l) = OTHER.with(|o| o.borrow().as_ref().map(|w| w.0.clone())) { return l; } WORDS.read().unwrap().as_ref().map_or("en".into(), |w| w.0.clone()) }
pub fn day(d: usize) -> &'static str { let l = now(); DAYS.iter().find(|x| x.0 == base(&l)).unwrap_or(&DAYS[1]).1[d % 7] }
pub fn month(m: usize) -> &'static str { let l = now(); MONTHS.iter().find(|x| x.0 == base(&l)).unwrap_or(&MONTHS[1]).1[m % 12] }
/// The month beside a day: "29 декабря".
fn of_month(m: usize) -> &'static str { const RU: [&str; 12] = ["января", "февраля", "марта", "апреля", "мая", "июня", "июля", "августа", "сентября", "октября", "ноября", "декабря"]; const UK: [&str; 12] = ["січня", "лютого", "березня", "квітня", "травня", "червня", "липня", "серпня", "вересня", "жовтня", "листопада", "грудня"]; const PL: [&str; 12] = ["stycznia", "lutego", "marca", "kwietnia", "maja", "czerwca", "lipca", "sierpnia", "września", "października", "listopada", "grudnia"]; match now().as_str() { "ru" => RU[m % 12], "uk" => UK[m % 12], "pl" => PL[m % 12], _ => month(m) } }
/// The signs for year, month and day where the year comes first.
fn signs() -> Option<[&'static str; 3]> { match now().as_str() { "ja" | "zh" => Some(["年", "月", "日"]), "ko" => Some(["년 ", "월 ", "일"]), _ => None } }
fn half(h: u32) -> &'static str { let l = now(); let v = match l.as_str() { "ja" => ["午前", "午後"], "ko" => ["오전", "오후"], "zh" => ["上午", "下午"], _ => ["AM", "PM"] }; v[(h >= 12) as usize] }
/// A day in one letter.
pub fn letter_day(d: usize) -> String { let n = day(d); (if now() == "zh" { n.chars().last() } else { n.chars().next() }).map(String::from).unwrap_or_default().to_uppercase() }
pub fn short(s: &str) -> String { s.chars().take(3).collect() }
/// A day in a few letters: three, and two in German.
pub fn short_day(d: usize) -> String { let few = |s: &str| s.split(' ').nth(d % 7).unwrap_or("").to_string(); match now().as_str() { "ru" => return few("вс пн вт ср чт пт сб"), "uk" => return few("нд пн вт ср чт пт сб"), "pl" => return few("niedz. pon. wt. śr. czw. pt. sob."), "tr" => return few("Paz Pzt Sal Çar Per Cum Cmt"), "ja" => return few("日 月 火 水 木 金 土"), "ko" => return few("일 월 화 수 목 금 토"), "zh" => return few("周日 周一 周二 周三 周四 周五 周六"), _ => {} } day(d).chars().take(if now() == "de" { 2 } else { 3 }).collect() }
/// A month in a few letters: "juin" and "juil" are not told apart with three.
pub fn short_month(m: usize) -> String { let n = month(m); if signs().is_some() { return n.into(); } n.chars().take(if now() == "fr" && matches!(m % 12, 5 | 6) { 4 } else { 3 }).collect() }
pub fn cap(s: &str) -> String { let mut c = s.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str()) }

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Time { pub y: i32, pub mon: usize, pub day: u32, pub wday: usize, pub h: u32, pub m: u32, pub s: u32 }
/// The clock on the wall here, as the machine has it.
pub fn local(t: i64) -> libc::tm { unsafe { let t = t as libc::time_t; let mut m: libc::tm = std::mem::zeroed(); #[cfg(unix)] libc::localtime_r(&t, &mut m); #[cfg(windows)] libc::localtime_s(&mut m, &t); m } }
/// How many seconds the clock here is ahead of Greenwich at that time.
pub fn ahead(t: f64) -> f64 { let t = t.floor(); let m = at(t); let (y, mo) = if m.mon < 2 { (m.y as i64 - 1, m.mon as i64 + 10) } else { (m.y as i64, m.mon as i64 - 2) }; let days = 365 * y + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) + (mo * 306 + 5) / 10 + m.day as i64 - 1 - 719468; (days * 86400 + m.h as i64 * 3600 + m.m as i64 * 60 + m.s as i64) as f64 - t }
/// The moment `t` (seconds since 1970) where the user is.
pub fn at(t: f64) -> Time { let tm = local(t.floor() as i64); Time { y: tm.tm_year + 1900, mon: tm.tm_mon as usize, day: tm.tm_mday as u32, wday: tm.tm_wday as usize, h: tm.tm_hour as u32, m: tm.tm_min as u32, s: tm.tm_sec as u32 } }
/// And back; days and months beyond the end go on into the next.
pub fn secs(y: i32, mon: i32, day: i32, h: i32, m: i32, s: i32) -> f64 { unsafe { let mut tm: libc::tm = std::mem::zeroed(); tm.tm_year = y - 1900; tm.tm_mon = mon; tm.tm_mday = day; tm.tm_hour = h; tm.tm_min = m; tm.tm_sec = s; tm.tm_isdst = -1; #[cfg(unix)] use libc::mktime; #[cfg(windows)] extern "C" { #[link_name = "_mktime64"] fn mktime(t: *mut libc::tm) -> i64; } mktime(&mut tm) as f64 } }
static WAY: RwLock<(bool, bool)> = RwLock::new((true, false));
/// How this person writes the hours (24 or 12) and the days (the month first).
pub fn way(h24: bool, us: bool) { *WAY.write().unwrap() = (h24, us); }
pub fn h24() -> bool { WAY.read().unwrap().0 }
/// A pattern as it is written where the person is: "d MMMM, HH:mm" is
/// "MMMM d, h:mm a" in America.
fn shape(p: &str) -> String {
    let (h24, us) = *WAY.read().unwrap(); let mut p = p.to_string(); if let Some([y, mo, d]) = signs() { return far(p, h24, y, mo, d); } if !h24 { p = p.replace("HH:mm:ss", "h:mm:ss a").replace("HH:mm", "h:mm a"); }
    if us { if let Some(i) = p.find("d MMM").filter(|i| !p[..*i].ends_with('d')) { let e = i + 2 + p[i + 2..].bytes().take_while(|c| *c == b'M').count(); let (mut head, mut rest) = (p[..i].to_string(), p[e..].to_string()); if head.ends_with("E ") { head = format!("{}, ", head.trim_end()); } if rest.starts_with(" y") { rest = format!(",{rest}"); } p = format!("{head}{} d{rest}", &p[i + 2..e]); } }
    p
}
/// "EEEE d MMMM yyyy, HH:mm" in Japanese, Korean and Chinese: "yyyy年M月d日 EEEE HH:mm".
fn far(mut p: String, h24: bool, y: &str, mo: &str, d: &str) -> String {
    if !h24 { p = p.replace("HH:mm:ss", "a h:mm:ss").replace("HH:mm", "a h:mm"); } let month = |s: &str| s.bytes().take_while(|c| *c == b'M').count();
    let (a, b, day) = if let Some(i) = p.find("d MMM") { (i, i + 2 + month(&p[i + 2..]), true) } else if let Some(i) = p.find("MMM") { (i, i + month(&p[i..]), false) } else { return p }; let mut head = p[..a].to_string(); let mut rest = p[b..].to_string();
    let e = { let h = head.trim_end().trim_end_matches(','); let n = h.bytes().rev().take_while(|c| *c == b'E').count(); let e = h[h.len() - n..].to_string(); if n > 0 { head = h[..h.len() - n].into(); } e }; let year = if let Some(r) = rest.strip_prefix(" yyyy").or(rest.strip_prefix(", yyyy")) { rest = r.into(); format!("yyyy'{y}'") } else { String::new() }; if let Some(r) = rest.strip_prefix(',') { rest = r.into(); }
    if !day && year.is_empty() { return p; } format!("{head}{year}M'{}'{}{}{rest}", if day { mo } else { mo.trim_end() }, if day { format!("d'{d}'") } else { String::new() }, if e.is_empty() { e } else { format!(" {e}") })
}
/// "EEEE d MMMM yyyy, HH:mm": what stands between '…' stays as it is.
pub fn fmt(t: &Time, p: &str) -> String {
    let p = &shape(p); let c: Vec<char> = p.chars().collect(); let mut i = 0; let mut o = String::new();
    while i < c.len() { if c[i] == '\'' { i += 1; while i < c.len() && c[i] != '\'' { o.push(c[i]); i += 1; } i += 1; continue; } let k = c[i]; let mut n = 1; while c.get(i + n) == Some(&k) { n += 1; }
        match k { 'y' => o += &if n == 2 { format!("{:02}", t.y % 100) } else { t.y.to_string() }, 'M' => match n { 1 => o += &(t.mon + 1).to_string(), 2 => o += &format!("{:02}", t.mon + 1), 3 => o += &short_month(t.mon), _ => o += if c.contains(&'d') { of_month(t.mon) } else { month(t.mon) } }, 'd' => o += &if n > 1 { format!("{:02}", t.day) } else { t.day.to_string() }, 'E' => o += &if n > 3 { day(t.wday).to_string() } else { short_day(t.wday) }, 'H' => o += &if n > 1 { format!("{:02}", t.h) } else { t.h.to_string() }, 'h' => o += &((t.h + 11) % 12 + 1).to_string(), 'm' => o += &format!("{:02}", t.m), 's' => o += &format!("{:02}", t.s), 'a' => o += half(t.h), k => for _ in 0..n { o.push(k) } } i += n; } o
}
pub fn which() -> String { now() }
pub fn time() -> Time {
    if let Ok(t) = std::env::var("ASTRA_TIME") { let v: Vec<u32> = t.split(['-', ' ', ':']).filter_map(|x| x.parse().ok()).collect(); if v.len() >= 5 { return Time { y: v[0] as i32, mon: v[1] as usize - 1, day: v[2], wday: weekday(v[0] as i32, v[1] as usize - 1, v[2]), h: v[3], m: v[4], s: 0 }; } }
    at(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64()))
}
pub fn weekday(y: i32, mon: usize, d: u32) -> usize { let t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4]; let y = if mon < 2 { y - 1 } else { y }; ((y + y / 4 - y / 100 + y / 400 + t[mon] + d as i32) % 7) as usize }
pub fn month_len(y: i32, mon: usize) -> u32 { match mon { 1 => if y % 4 == 0 && y % 100 != 0 || y % 400 == 0 { 29 } else { 28 }, 3 | 5 | 8 | 10 => 30, _ => 31 } }
pub fn clock(t: &Time, h24: bool) -> String { if h24 { format!("{:02}:{:02}", t.h, t.m) } else if signs().is_some() { format!("{} {}:{:02}", half(t.h), (t.h + 11) % 12 + 1, t.m) } else { format!("{}:{:02} {}", (t.h + 11) % 12 + 1, t.m, if t.h < 12 { "AM" } else { "PM" }) } }
/// Large, where only the time stands: without AM and PM.
pub fn face(t: &Time, h24: bool) -> String { if h24 { clock(t, true) } else { format!("{}:{:02}", (t.h + 11) % 12 + 1, t.m) } }
pub fn long_day(t: &Time) -> String { let l = now(); match l.as_str() { "en" | "ja" | "ko" | "zh" => fmt(t, "EEEE d MMMM"), "ru" | "uk" | "pl" => format!("{}, {} {}", cap(day(t.wday)), t.day, of_month(t.mon)), "tr" => format!("{} {} {}", t.day, month(t.mon), day(t.wday)), "de" => format!("{}, {}. {}", day(t.wday), t.day, month(t.mon)), _ => format!("{} {} {}", cap(day(t.wday)), t.day, month(t.mon)) } }
#[cfg(test)]
mod tests { use super::*;
    #[test] fn for_a_while_in_another_language() { let (b, c) = within("de", || (day(1), within("fr", || day(1)))); assert_eq!((b, c), ("Montag", "lundi")); assert_eq!(within("nl", || t("Done.")), "Done."); }
    // (one after the other: how dates are written is one setting for all)
    fn written_far_away() {
        let t = Time { y: 2026, mon: 11, day: 5, wday: 6, h: 15, m: 4, s: 9 }; let say = |l: &str, p: &str| within(l, || fmt(&t, p)); assert_eq!(say("ja", "EEEE d MMMM yyyy"), "2026年12月5日 土曜日"); assert_eq!(say("zh", "E d MMM"), "12月5日 周六"); assert_eq!(say("ko", "d MMMM yyyy"), "2026년 12월 5일"); assert_eq!(say("ko", "MMMM yyyy"), "2026년 12월"); assert_eq!(say("ja", "MMMM"), "12月");
        assert_eq!(say("ru", "d MMMM yyyy"), "5 декабря 2026"); assert_eq!(say("ru", "MMMM yyyy"), "декабрь 2026"); assert_eq!(say("uk", "E d MMMM"), "сб 5 грудня"); assert_eq!(within("ru", || long_day(&t)), "Суббота, 5 декабря"); assert_eq!(within("es-419", || day(1)), "lunes"); assert_eq!(within("zh", || letter_day(1)), "一"); assert_eq!(within("tr", || long_day(&t)), "5 Aralık Cumartesi"); assert_eq!(say("tr", "E d MMM"), "Cmt 5 Ara"); assert_eq!(within("pl", || long_day(&t)), "Sobota, 5 grudnia"); assert_eq!(say("pl", "d MMMM yyyy"), "5 grudnia 2026"); assert_eq!(say("pl", "MMMM yyyy"), "grudzień 2026"); assert_eq!(within("pl", || dec("1.5 GB")), "1,5 GB"); assert_eq!(say("ja", "yyyy-MM-dd"), "2026-12-05");
    }
    #[test] fn written_as_people_do() { written_far_away();
        { let mut t = Time { y: 2026, mon: 6, day: 9, wday: 4, h: 15, m: 4, s: 9 }; way(true, false); set("fr"); assert_eq!(fmt(&t, "E d MMM"), "jeu 9 juil"); t.mon = 5; assert_eq!(fmt(&t, "MMM"), "juin"); t.mon = 7; assert_eq!(fmt(&t, "MMM"), "aoû"); set("de"); assert_eq!(fmt(&t, "E"), "Do"); set("en"); assert_eq!(fmt(&t, "E d MMM"), "Thu 9 Aug"); }
        let t = Time { y: 2026, mon: 11, day: 5, wday: 6, h: 15, m: 4, s: 9 }; set("en"); way(true, false); assert_eq!(fmt(&t, "EEEE d MMMM yyyy, HH:mm"), "Saturday 5 December 2026, 15:04"); way(false, true); assert_eq!(fmt(&t, "EEEE d MMMM yyyy, HH:mm"), "Saturday, December 5, 2026, 3:04 PM"); assert_eq!(fmt(&t, "d MMM"), "Dec 5"); assert_eq!(fmt(&t, "yyyy-MM-dd HH.mm.ss"), "2026-12-05 15.04.09"); assert_eq!(long_day(&t), "Saturday, December 5"); } }
