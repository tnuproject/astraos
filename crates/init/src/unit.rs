//! What runs in the background: files of the form that systemd made common, as
//! far as programs of Debian bring them and we need them. Ours lie in
//! /System/Library/Astra/services; what somebody has added is switched on in
//! /etc/systemd/system/*.wants, as the packages of Debian do it themselves.
use crate::text;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const OURS: &str = "/System/Library/Astra/services";
const PLACES: [&str; 5] = ["/etc/systemd/system", "/run/systemd/system", "/usr/local/lib/systemd/system", "/usr/lib/systemd/system", "/lib/systemd/system"];
#[derive(Clone, Copy, Debug, PartialEq, Default)] pub enum Kind { #[default] Stays, Once, Forks }
#[derive(Clone, Copy, Debug, PartialEq, Default)] pub enum Again { #[default] Never, Fail, Always }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Unit {
    pub name: String, pub what: String, pub before: Vec<String>, pub run: Vec<String>, pub after_run: Vec<String>, pub end: Vec<String>, pub kind: Kind, pub again: Again, pub after: Vec<String>, pub user: String, pub group: String, pub env: Vec<(String, String)>, pub env_files: Vec<String>, pub dir: String,
    /// folders made for it: where, name, rights
    pub makes: Vec<(&'static str, String)>, pub umask: Option<u32>, pub pid: String, pub remains: bool, /// only where this is there ("!": is not)
    pub ifs: Vec<String>, /// it can be used once this is there
    pub ready: String, /// it sees a /sys that cannot be written, as in a container: then it does not wait for udev, which FreeTNU does not have
    pub alone: bool, /// so many seconds after everything else
    pub late: u64, pub ours: bool, pub masked: bool,
}
/// Words, with quotes and backslashes, and what may stand for something else.
pub fn words(l: &str, inst: &str, env: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    let mut v: Vec<String> = vec![]; let mut w = String::new(); let mut in_ = false; let mut q: Option<char> = None; let mut c = l.chars().peekable();
    while let Some(x) = c.next() { match (x, q) {
        ('\\', _) => { in_ = true; match c.next() { Some('n') => w.push('\n'), Some('t') => w.push('\t'), Some('s') => w.push(' '), Some(y) => w.push(y), None => {} } } (x, Some(y)) if x == y => q = None, ('"' | '\'', None) => { q = Some(x); in_ = true; }
        ('%', _) => { in_ = true; match c.next() { Some('i' | 'I') => w += inst, Some('t') => w += "/run", Some('S') => w += "/var/lib", Some('C') => w += "/var/cache", Some('L') => w += "/var/log", Some('H') => w += &text("/proc/sys/kernel/hostname"), Some('%') => w.push('%'), Some(y) => { w.push('%'); w.push(y); } None => w.push('%') } }
        ('$', _) => { let brace = c.peek() == Some(&'{'); if brace { c.next(); } if c.peek() == Some(&'$') { c.next(); w.push('$'); in_ = true; continue; } let mut n = String::new(); while let Some(y) = c.peek() { if y.is_ascii_alphanumeric() || *y == '_' { n.push(*y); c.next(); } else { break; } } if brace && c.peek() == Some(&'}') { c.next(); } let t = env(&n).unwrap_or_default(); if brace || q.is_some() || in_ { in_ = true; w += &t; } else { let p: Vec<String> = t.split_whitespace().map(String::from).collect(); if c.peek().is_none_or(|y| y.is_whitespace()) { v.extend(p); } else { w += &t; in_ = true; } } }
        (x, None) if x.is_whitespace() => { if in_ { v.push(std::mem::take(&mut w)); in_ = false; } } (x, _) => { in_ = true; w.push(x); } } }
    if in_ { v.push(w); } v
}
fn secs(s: &str) -> u64 { let n: String = s.chars().take_while(|c| c.is_ascii_digit()).collect(); n.parse().unwrap_or(0) }
fn yes(s: &str) -> bool { matches!(s.to_lowercase().as_str(), "yes" | "true" | "on" | "1") }
impl Unit {
    pub fn read(name: &str, t: &str) -> Unit { let mut u = Unit { name: name.into(), ..Default::default() }; u.add(t); u }
    /// The lines of a file, or of one beside it that changes some of them.
    pub fn add(&mut self, t: &str) {
        let u = self; let mut part = String::new(); let joined = t.replace("\\\n", " "); for l in joined.lines() {
            let l = l.trim(); if l.is_empty() || l.starts_with(['#', ';']) { continue; } if l.starts_with('[') { part = l.trim_matches(['[', ']']).to_string(); continue; } let Some((k, v)) = l.split_once('=') else { continue }; let (k, v) = (k.trim(), v.trim().to_string());
            let all = |l: &mut Vec<String>, v: String| if v.is_empty() { l.clear() } else { l.push(v) };
            match (part.as_str(), k) {
                ("Unit", "Description") | ("Service", "Description") => u.what = v, ("Unit", "After") | ("Service", "After") => u.after.extend(v.split_whitespace().map(|x| x.trim_end_matches(".service").to_string())),
                ("Unit", "ConditionPathExists" | "AssertPathExists" | "ConditionPathIsDirectory") => u.ifs.push(v), ("Service", "If") => u.ifs.push(v), ("Service", "Ready") => u.ready = v, ("Service", "Late") => u.late = secs(&v), ("Service", "NoUdev") => u.alone = yes(&v),
                ("Service", "ExecStartPre" | "ExecCondition") => all(&mut u.before, v), ("Service", "ExecStart" | "Exec") => all(&mut u.run, v), ("Service", "ExecStartPost") => all(&mut u.after_run, v), ("Service", "ExecStop") => all(&mut u.end, v),
                ("Service", "Type") => u.kind = match v.as_str() { "oneshot" => Kind::Once, "forking" => Kind::Forks, _ => Kind::Stays }, ("Service", "Restart") => u.again = match v.as_str() { "no" => Again::Never, "always" | "on-success" => Again::Always, _ => Again::Fail }, ("Service", "RemainAfterExit") => u.remains = yes(&v),
                ("Service", "User") => u.user = v, ("Service", "Group") => u.group = v, ("Service", "WorkingDirectory") => u.dir = v.trim_start_matches('-').into(), ("Service", "UMask") => u.umask = u32::from_str_radix(&v, 8).ok(), ("Service", "PIDFile") => u.pid = if v.starts_with('/') { v } else { format!("/run/{v}") },
                ("Service", "Environment") => u.env.extend(words(&v, "", &|_| None).iter().filter_map(|w| w.split_once('=')).map(|(a, b)| (a.to_string(), b.to_string()))), ("Service", "EnvironmentFile") => u.env_files.push(v),
                ("Service", "RuntimeDirectory" | "StateDirectory" | "CacheDirectory" | "LogsDirectory" | "ConfigurationDirectory") => { let at = match k.as_bytes()[0] { b'R' => "/run", b'S' => "/var/lib", b'L' => "/var/log", _ if k.starts_with("Ca") => "/var/cache", _ => "/etc" }; u.makes.extend(v.split_whitespace().map(|n| (at, n.split(':').next().unwrap_or(n).to_string()))); }
                _ => {}
            }
        }
    }
    pub fn there(&self) -> bool { self.ifs.iter().all(|i| { let i = i.trim_start_matches('|'); match i.strip_prefix('!') { Some(p) => !Path::new(p).exists(), None => Path::new(i).exists() } }) }
}
/// Services that exist for systemd alone, or whose work we do in another way.
pub fn left(n: &str) -> bool { let n = n.split('@').next().unwrap_or(n); n.starts_with("systemd-") || ["getty", "serial-getty", "autovt", "console-getty", "NetworkManager", "NetworkManager-dispatcher", "NetworkManager-wait-online", "bluetooth", "dbus", "dbus-broker", "wpa_supplicant", "elogind", "logind", "udev", "ModemManager", "udisks2", "upower", "power-profiles-daemon", "polkit", "fprintd", "usbmuxd", "e2scrub_reap", "apt-daily", "apt-daily-upgrade", "dpkg-db-backup", "nftables", "keyboard-setup", "console-setup", "networking", "rsync", "ssh-agent", "pcscd", "alsa-restore", "alsa-state", "hwclock", "procps", "kmod", "rescue", "emergency", "debug-shell", "chrony", "chronyd", "nvidia-suspend", "nvidia-resume", "nvidia-hibernate", "nvidia-powerd"].contains(&n) }
fn file(n: &str) -> Option<PathBuf> { PLACES.iter().map(|p| Path::new(p).join(format!("{n}.service"))).find(|p| p.exists()) }
/// One by its name: "cups", "sshd", "openvpn@work".
pub fn find(name: &str) -> Option<Unit> {
    let name = name.trim_end_matches(".service"); if name.contains('/') || name.is_empty() { return None; } let our = Path::new(OURS).join(format!("{name}.service")); if our.exists() { let mut u = Unit::read(name, &text(&our)); u.ours = true; let e = format!("/etc/astra/services/{name}.service"); if Path::new(&e).exists() { let t = text(&e); if t.is_empty() { u.masked = true; } u.add(&t); } return Some(u); }
    let base = name.split_once('@').map(|(a, _)| format!("{a}@")); let p = file(name).or_else(|| file(base.as_deref()?))?; if std::fs::canonicalize(&p).is_ok_and(|p| p == Path::new("/dev/null")) { return None; } let mut u = Unit::read(name, &text(&p));
    for d in PLACES.iter().rev() { for b in [Some(name), base.as_deref()].into_iter().flatten() { let mut l: Vec<PathBuf> = std::fs::read_dir(format!("{d}/{b}.service.d")).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "conf")).collect(); l.sort(); for f in l { u.add(&text(f)); } } } Some(u)
}
/// All of ours, and what others have switched on.
pub fn all() -> Vec<Unit> {
    let mut m: BTreeMap<String, Unit> = BTreeMap::new(); let names = |d: &str| -> Vec<String> { std::fs::read_dir(d).into_iter().flatten().flatten().filter_map(|f| f.file_name().to_str()?.strip_suffix(".service").map(String::from)).collect() };
    for n in names(OURS) { if let Some(u) = find(&n) { m.insert(n, u); } } for t in ["multi-user", "graphical", "sysinit", "basic", "default", "network-online"] { for n in names(&format!("/etc/systemd/system/{t}.target.wants")) { if left(&n) || m.contains_key(&n) { continue; } if let Some(mut u) = find(&n) { u.late = u.late.max(4); m.insert(n, u); } } }
    // (programs that bring only a script of the old kind)
    for f in std::fs::read_dir("/etc/rc2.d").into_iter().flatten().flatten() { let n = f.file_name().to_string_lossy().to_string(); let Some(n) = n.strip_prefix('S').map(|n| n.trim_start_matches(|c: char| c.is_ascii_digit()).to_string()) else { continue }; if left(&n) || ["network-manager", "x11-common", "cryptdisks", "hostname.sh", "rc.local", "rmnologin", "single", "sudo", "plymouth", "wpasupplicant", "bluetooth", "saned", "alsa-utils"].contains(&n.as_str()) || m.contains_key(&n) || file(&n).is_some() { continue; } let s = format!("/etc/init.d/{n}"); if !Path::new(&s).exists() { continue; }
        m.insert(n.clone(), Unit { name: n.clone(), what: n, run: vec![format!("{s} start")], end: vec![format!("{s} stop")], kind: Kind::Once, remains: true, late: 4, ..Default::default() }); }
    m.into_values().collect()
}
pub fn words_of(u: &Unit, l: &str, env: &[(String, String)]) -> Vec<String> { let i = u.name.split_once('@').map_or("", |x| x.1); words(l, i, &|n| if n == "MAINPID" { Some(text(&u.pid)) } else { env.iter().rev().find(|e| e.0 == n).map(|e| e.1.clone()) }) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn a_unit_of_debian() {
        let u = Unit::read("cups", "[Unit]\nDescription=CUPS Scheduler\nAfter=network.target nss-user-lookup.target dbus.service\nRequires=cups.socket\n\n[Service]\nExecStart=/usr/sbin/cupsd -l\nType=notify\nRestart=on-failure\nRuntimeDirectory=cups cups/certs\nEnvironment=A=1 \"B=two words\"\n[Install]\nWantedBy=printer.target multi-user.target\n");
        assert_eq!((u.what.as_str(), u.kind, u.again), ("CUPS Scheduler", Kind::Stays, Again::Fail)); assert_eq!(u.run, ["/usr/sbin/cupsd -l"]); assert!(u.after.contains(&"dbus".into())); assert_eq!(u.env, [("A".to_string(), "1".to_string()), ("B".into(), "two words".into())]); assert_eq!(u.makes[1], ("/run", "cups/certs".to_string()));
    }
    #[test] fn what_is_written_beside_it() { let mut u = Unit::read("a", "[Service]\nExecStart=/a\n"); u.add("[Service]\nExecStart=\nExecStart=/b \\\n  -x\n"); assert_eq!(u.run, ["/b    -x"]); }
    #[test] fn words_and_what_they_stand_for() {
        let e = |n: &str| (n == "OPTS").then(|| "-a -b".to_string()); assert_eq!(words("/usr/sbin/sshd -D $OPTS", "", &e), ["/usr/sbin/sshd", "-D", "-a", "-b"]); assert_eq!(words("/x ${OPTS} \"$OPTS\" 'a b' %i $NO", "tun0", &e), ["/x", "-a -b", "-a -b", "a b", "tun0"]); assert_eq!(words("sh -c 'kill -HUP $$MAINPID' a\\x", "", &e), ["sh", "-c", "kill -HUP $MAINPID", "ax"]);
    }
}
