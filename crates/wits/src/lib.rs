//! What Miria does with words before and after she thinks, the same on a computer and on a phone: what was asked, sums, what has to
//! be looked up, and what comes back from the model and from the web.
use serde_json::{json, Value};

/// How well does it match? Beginning of a word counts most.
pub fn score(q: &str, s: &str) -> Option<i32> {
    let s = plain(s); let q = plain(q); if q.is_empty() { return None; } if s == q { return Some(1000); } if s.starts_with(&q) { return Some(900 - s.len() as i32); } if let Some(i) = s.find(&q) { let word = s[..i].chars().last().is_none_or(|c| !c.is_alphanumeric()); return Some(if word { 700 } else { 400 } - s.len() as i32); }
    if q.len() < 2 { return None; } let mut it = s.char_indices(); let (mut last, mut gaps) = (0, 0); for c in q.chars() { let (i, _) = it.by_ref().find(|x| x.1 == c)?; if i > last + 1 { gaps += 1; } last = i; } (gaps <= 1 && q.len() > 2).then(|| 200 - gaps * 60 - s.len() as i32)
}
pub fn plain(s: &str) -> String { s.to_lowercase().chars().map(|c| match c { 'à' | 'á' | 'â' | 'ã' | 'ä' => 'a', 'è' | 'é' | 'ê' | 'ë' => 'e', 'ì' | 'í' | 'î' | 'ï' => 'i', 'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o', 'ù' | 'ú' | 'û' | 'ü' => 'u', 'ç' => 'c', 'ñ' => 'n', c => c }).collect() }

/// Work out a sum: `12*(3+4)`, `15% of 80`, `sqrt(2)`, `2^10`.
pub fn sum(s: &str) -> Option<f64> {
    let s = plain(s).replace("% of ", "%*").replace("% di ", "%*").replace("% de ", "%*").replace("×", "*").replace("÷", "/").replace(':', "/"); if !s.chars().any(|c| c.is_ascii_digit() || c == 'π') || !s.chars().any(|c| "+-*/^%(".contains(c)) { return None; } let c: Vec<char> = s.chars().filter(|c| !c.is_whitespace()).map(|c| if c == ',' { '.' } else { c }).collect(); let mut i = 0;
    fn add(c: &[char], i: &mut usize) -> Option<f64> { let mut a = mul(c, i)?; while *i < c.len() { match c[*i] { '+' => { *i += 1; a += mul(c, i)?; } '-' => { *i += 1; a -= mul(c, i)?; } _ => break } } Some(a) }
    fn mul(c: &[char], i: &mut usize) -> Option<f64> { let mut a = pow(c, i)?; while *i < c.len() { match c[*i] { '*' => { *i += 1; a *= pow(c, i)?; } '/' => { *i += 1; a /= pow(c, i)?; } '(' => a *= pow(c, i)?, _ => break } } Some(a) }
    fn pow(c: &[char], i: &mut usize) -> Option<f64> { if *i < c.len() && c[*i] == '-' { *i += 1; return Some(-pow(c, i)?); } let mut a = one(c, i)?; while *i < c.len() && c[*i] == '%' { *i += 1; a /= 100.0; } if *i < c.len() && c[*i] == '^' { *i += 1; a = a.powf(pow(c, i)?); } Some(a) }
    fn one(c: &[char], i: &mut usize) -> Option<f64> { let s = *i; match *c.get(s)? { '(' => { *i += 1; let v = add(c, i)?; if c.get(*i) == Some(&')') { *i += 1; } Some(v) } 'π' => { *i += 1; Some(std::f64::consts::PI) } x if x.is_ascii_digit() || x == '.' => { while *i < c.len() && (c[*i].is_ascii_digit() || c[*i] == '.') { *i += 1; } c[s..*i].iter().collect::<String>().parse().ok() } x if x.is_alphabetic() => { while *i < c.len() && c[*i].is_alphabetic() { *i += 1; } let n: String = c[s..*i].iter().collect(); if n == "pi" { return Some(std::f64::consts::PI); } let v = one(c, i)?; Some(match n.as_str() { "sqrt" | "radice" => v.sqrt(), "sin" => v.to_radians().sin(), "cos" => v.to_radians().cos(), "tan" => v.to_radians().tan(), "ln" => v.ln(), "log" => v.log10(), "abs" => v.abs(), _ => return None }) } _ => None } }
    let v = add(&c, &mut i)?; (i == c.len() && v.is_finite()).then_some(v)
}
pub fn number(v: f64) -> String { let s = if v != 0.0 && (v.abs() >= 1e15 || v.abs() < 1e-6) { format!("{v:e}") } else { let s = format!("{v:.8}"); s.trim_end_matches('0').trim_end_matches('.').to_string() }; let (a, b) = s.split_once('.').map_or((s.clone(), String::new()), |(a, b)| (a.into(), b.into())); if b.contains('e') || a.contains('e') { return s; } let neg = a.starts_with('-'); let d: Vec<char> = a.trim_start_matches('-').chars().rev().collect(); let mut o = String::new(); for (i, c) in d.iter().enumerate() { if i > 0 && i % 3 == 0 && d.len() > 4 { o.push('\u{202f}'); } o.push(*c); } format!("{}{}{}", if neg { "-" } else { "" }, o.chars().rev().collect::<String>(), if b.is_empty() { String::new() } else { format!(",{b}") }) }
/// `10 km in mi`, `70 kg in lb`, `20 c in f`
pub fn convert(q: &str) -> Option<String> {
    const U: [(&str, u8, f64); 34] = [("mm", 0, 0.001), ("cm", 0, 0.01), ("m", 0, 1.0), ("km", 0, 1000.0), ("in", 0, 0.0254), ("inch", 0, 0.0254), ("pollici", 0, 0.0254), ("ft", 0, 0.3048), ("piedi", 0, 0.3048), ("yd", 0, 0.9144), ("mi", 0, 1609.344), ("miglia", 0, 1609.344), ("mg", 1, 1e-6), ("g", 1, 0.001), ("kg", 1, 1.0), ("t", 1, 1000.0), ("oz", 1, 0.0283495), ("lb", 1, 0.453592), ("libbre", 1, 0.453592), ("ml", 2, 0.001), ("cl", 2, 0.01), ("l", 2, 1.0), ("gal", 2, 3.785411), ("s", 3, 1.0), ("min", 3, 60.0), ("h", 3, 3600.0), ("ore", 3, 3600.0), ("d", 3, 86400.0), ("giorni", 3, 86400.0), ("kb", 4, 1e3), ("mb", 4, 1e6), ("gb", 4, 1e9), ("tb", 4, 1e12), ("gib", 4, 1073741824.0)];
    let q = plain(q).replace("->", " in ").replace('°', " ").replace(" to ", " in ").replace(" a ", " in ").replace(',', "."); let w: Vec<&str> = q.split_whitespace().collect(); let (n, a, b) = match w.as_slice() { [n, a, "in", b] => (n.parse::<f64>().ok()?, *a, *b), [x, "in", b] => { let i = x.find(|c: char| c.is_alphabetic())?; (x[..i].parse().ok()?, &x[i..], *b) } _ => return None };
    let temp = |s: &str| matches!(s, "c" | "f" | "k"); if temp(a) && temp(b) { let c = match a { "f" => (n - 32.0) / 1.8, "k" => n - 273.15, _ => n }; return Some(format!("{} °{}", number(match b { "f" => c * 1.8 + 32.0, "k" => c + 273.15, _ => c }), b.to_uppercase())); } let f = |s: &str| U.iter().find(|u| u.0 == s); let (x, y) = (f(a)?, f(b)?); (x.1 == y.1).then(|| format!("{} {b}", number((n * x.2 / y.2 * 1e6).round() / 1e6)))
}

/// First words that say what is wanted, in the languages of the system.
pub fn has(q: &str, w: &[&str]) -> bool { w.iter().any(|w| q.contains(w)) }
pub fn after<'a>(q: &'a str, w: &[&str]) -> Option<&'a str> { w.iter().filter_map(|w| q.find(w).map(|i| q[i + w.len()..].trim())).filter(|r| !r.is_empty()).min_by_key(|r| r.len()) }
pub fn digits(q: &str) -> Option<f32> { q.split(|c: char| !c.is_ascii_digit()).find(|s| !s.is_empty())?.parse().ok() }

/// Only what is meant for the person, without the signs of markdown.
pub fn clean(s: &str) -> String { let s = match s.rfind("</think>") { Some(i) => &s[i + 8..], None if s.trim_start().starts_with("<think") => "", None => s }; s.trim().replace("**", "").replace("### ", "").replace("## ", "").replace('`', "") }
/// What to look up before she thinks. A small mind rather invents a name or a
/// price than says that it does not know, so who, when, where and how much, and
/// whatever changes from day to day, is looked up first.
pub fn facts(turns: &[Value]) -> Option<String> {
    let mine: Vec<&str> = turns.iter().filter(|x| x["role"] == "user").filter_map(|x| x["content"].as_str()).collect(); let s = mine.last()?.trim(); let q = format!(" {} ", plain(s).replace(['?', '!', '.', ',', ':', ';', '\'', '\u{2019}'], " ")); let words = q.split_whitespace().count(); if words > 30 { return None; }
    // (about the two of them, or something to write: nothing the web knows)
    if has(&q, &[" sei ", " ti chiami", " tuo ", " tua ", " mio ", " mia ", " miei ", " are you", " your ", " my ", " eres ", " mi ", " mein", " dein", " scrivi", " scrivimi", " write ", " traduci", " translate", " escribe", " ecris", " schreib", " escreve", " riassumi", " summar"]) { return None; }
    let asks = [" chi ", " quando ", " dove ", " quanto costa", " quanti ", " quante ", " quanto e ", " who ", " when ", " where ", " how much ", " how many ", " how old ", " how tall ", " quien ", " cuando ", " donde ", " cuanto", " cuanta", " qui ", " quand ", " ou se ", " combien", " wer ", " wann ", " wo ", " wie viel", " quem ", " onde ", " quanto custa"]; let new = [" ultimo ", " ultima ", " ultimi ", " ultime ", " attuale", " oggi ", " ieri ", " domani ", " adesso ", " recente", " recenti", " notizie", " novita", " prezzo", " prezzi", " risultat", " classifica", " vinto", " vincitor", " presidente", " uscita", " latest", " last ", " current", " today", " yesterday", " tomorrow", " recent", " news", " price", " score", " won ", " winner", " president", " release", " actual", " hoy ", " ayer ", " noticias", " precio", " aujourd", " hier ", " prix ", " dernier", " aktuell", " heute", " gestern", " nachrichten", " preis", " hoje ", " ontem ", " preco"];
    let year = q.split_whitespace().any(|w| w.len() == 4 && w.parse::<u32>().is_ok_and(|y| (2023..2100).contains(&y))); if !(has(&q, &asks) || has(&q, &new) || year) { return None; }
    let s = s.trim_end_matches(['?', '!', '.', ' ']); Some(match mine.len().checked_sub(2).map(|i| mine[i]) { Some(b) if words < 4 => format!("{} {s}", b.trim_end_matches(['?', '!', '.', ' '])), _ => s.into() })
}
/// The one thing she can do by herself.
pub fn tools() -> Value { json!([{ "type": "function", "function": { "name": "web_search", "description": "Search the web for news, facts, prices, people, anything recent or uncertain.", "parameters": { "type": "object", "properties": { "query": { "type": "string" } }, "required": ["query"] } } }]) }
/// An answer that is being written: the words so far, and what she wants looked up.
#[derive(Default)]
pub struct Said { pub said: String, pub asks: Vec<Value>, /// something came that was an answer
    pub good: bool }
#[derive(PartialEq, Debug)]
pub enum Heard { Words, More, End }
impl Said {
    /// One line of the stream (`data: {…}`).
    pub fn line(&mut self, l: &str) -> Heard {
        let Some(l) = l.strip_prefix("data: ") else { return Heard::More }; if l.trim() == "[DONE]" { return Heard::End; } let Ok(v) = serde_json::from_str::<Value>(l) else { return Heard::More }; let d = &v["choices"][0]["delta"]; self.good |= v["choices"][0].is_object(); let mut r = Heard::More;
        if let Some(x) = d["content"].as_str().filter(|x| !x.is_empty()) { self.said.push_str(x); r = Heard::Words; }
        for k in d["tool_calls"].as_array().into_iter().flatten() { let i = k["index"].as_u64().unwrap_or(0) as usize; if i > 4 { continue; } while self.asks.len() <= i { self.asks.push(json!({ "id": "", "type": "function", "function": { "name": "", "arguments": "" } })); } for (p, x) in [("/id", &k["id"]), ("/function/name", &k["function"]["name"]), ("/function/arguments", &k["function"]["arguments"])] { if let (Some(x), Some(o)) = (x.as_str(), self.asks[i].pointer_mut(p)) { *o = json!(o.as_str().unwrap_or("").to_string() + x); } } }
        r
    }
}
/// The page of DuckDuckGo for programs: name, address, a few words.
pub fn results(h: &str) -> Vec<(String, String, String)> {
    let mut v = vec![];
    for p in h.split("class=\"result__a\"").skip(1) { let href = p.split("href=\"").nth(1).and_then(|x| x.split('"').next()).unwrap_or(""); let href = href.split("uddg=").nth(1).map_or(href.to_string(), |x| unesc(x.split('&').next().unwrap_or(""))); let name = strip(p.split('>').nth(1).unwrap_or("").split("</a").next().unwrap_or("")); let name = if name.is_empty() { strip(p.split_once('>').map_or("", |x| x.1).split("</a>").next().unwrap_or("")) } else { name }; let sn = p.split("result__snippet").nth(1).and_then(|x| x.split_once('>')).map_or(String::new(), |x| strip(x.1.split("</a>").next().unwrap_or(""))); if href.starts_with("http") && !href.contains("duckduckgo.com/y.js") { v.push((name, href, sn)); } if v.len() > 8 { break; } } v
}
/// For an address: whatever is not a letter or a number is written as a number.
pub fn escape(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
fn unesc(s: &str) -> String { let b = s.as_bytes(); let mut o = vec![]; let mut i = 0; while i < b.len() { if b[i] == b'%' && i + 2 < b.len() { if let Ok(x) = u8::from_str_radix(&s[i + 1..i + 3], 16) { o.push(x); i += 3; continue; } } o.push(if b[i] == b'+' { b' ' } else { b[i] }); i += 1; } String::from_utf8_lossy(&o).into_owned() }
fn strip(s: &str) -> String { let mut o = String::new(); let mut t = false; for c in s.chars() { match c { '<' => t = true, '>' => t = false, c if !t => o.push(c), _ => {} } } o.replace("&amp;", "&").replace("&quot;", "\"").replace("&#x27;", "'").replace("&#39;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&nbsp;", " ").trim().to_string() }
/// Listen until it is quiet for a moment, then have the words written down.

#[cfg(test)]
mod tests { use super::*;
    #[test] fn sums() { assert_eq!(sum("12*(3+4)"), Some(84.0)); assert_eq!(sum("15% di 80"), Some(12.0)); assert_eq!(sum("2^10"), Some(1024.0)); assert_eq!(sum("2024"), None); assert_eq!(sum("ciao+"), None); assert_eq!(number(1234567.5), "1\u{202f}234\u{202f}567,5"); assert_eq!(convert("10 km in m").unwrap(), "10\u{202f}000 m"); assert_eq!(convert("100c in f").unwrap(), "212 °F"); }
    #[test] fn looks_up() { let u = |s: &str| json!({ "role": "user", "content": s }); for s in ["Chi ha vinto l'ultimo Gran Premio?", "When was the Eiffel Tower built?", "quanto costa un iPhone", "Notizie di oggi"] { assert!(facts(&[u(s)]).is_some(), "{s}"); } for s in ["Perché il cielo è blu?", "Chi sei?", "Scrivimi una poesia su chi parte", "Raccontami una barzelletta"] { assert!(facts(&[u(s)]).is_none(), "{s}"); } assert_eq!(facts(&[u("Parlami di Roma"), u("quanti abitanti?")]).as_deref(), Some("Parlami di Roma quanti abitanti")); }
    #[test] fn links() { assert_eq!(strip("<b>a</b> &amp; b"), "a & b"); assert_eq!(unesc("https%3A%2F%2Fa.b%2Fc"), "https://a.b/c"); }
    #[test] fn an_answer_as_it_is_written() {
        let mut s = Said::default(); let d = |x: Value| format!("data: {}", json!({ "choices": [{ "delta": x }] })); assert_eq!(s.line(""), Heard::More); assert_eq!(s.line(&d(json!({ "content": "Ci" }))), Heard::Words); s.line(&d(json!({ "content": "ao" }))); assert_eq!((s.said.as_str(), s.good), ("Ciao", true));
        for p in ["{\"que", "ry\":\"x\"}"] { s.line(&d(json!({ "tool_calls": [{ "index": 0, "id": if p.starts_with('{') { "a" } else { "" }, "function": { "arguments": p } }] }))); } assert_eq!(s.asks[0]["function"]["arguments"], "{\"query\":\"x\"}"); assert_eq!(s.line("data: [DONE]"), Heard::End);
    }
}
