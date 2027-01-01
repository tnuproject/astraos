//! The saved Wi-Fi networks belong to the computer, not to the name of its card. NetworkManager's `nmcli` ties each one to
//! the card it was joined with (`interface-name=wlo1`): a card that has another name with the other base, or an adapter in
//! another socket, would not join any of them. So that line goes, at every start and before NetworkManager.
use std::fs;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

pub const HOME: &str = "etc/NetworkManager/system-connections";

/// The text of a saved network without the name of a card; None: there is nothing to do.
fn loose(t: &str) -> Option<String> {
    let mut part = ""; let (mut wifi, mut tied) = (false, false); let mut o = String::with_capacity(t.len());
    for l in t.lines() {
        let w = l.trim(); if w.starts_with('[') { part = w; } let here = part == "[connection]";
        if here && matches!(w, "type=wifi" | "type=802-11-wireless") { wifi = true; }
        if here && w.starts_with("interface-name=") { tied = true; continue; }
        o.push_str(l); o.push('\n');
    }
    (wifi && tied).then_some(o)
}
/// (They hold passwords: only root reads them, the new one too, from its first moment.)
pub fn free(root: &Path) -> usize {
    let mut n = 0; for f in fs::read_dir(root.join(HOME)).into_iter().flatten().flatten() {
        let p = f.path(); if p.extension().is_none_or(|e| e != "nmconnection") || p.is_symlink() { continue; }
        let Some(t) = fs::read_to_string(&p).ok().and_then(|t| loose(&t)) else { continue }; let new = p.with_extension("astra-new"); let _ = fs::remove_file(&new);
        if fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&new).and_then(|mut f| { f.write_all(t.as_bytes())?; f.sync_all() }).is_ok() && fs::rename(&new, &p).is_ok() { n += 1; } else { let _ = fs::remove_file(&new); }
    } n
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    const W: &str = "[connection]\nid=Casa\nuuid=1\ntype=wifi\ninterface-name=wlo1\n\n[wifi]\nmode=infrastructure\nssid=Casa\n\n[wifi-security]\nkey-mgmt=wpa-psk\npsk=interface-name=x\n";
    #[test] fn only_wifi() {
        let l = loose(W).unwrap(); assert_eq!(l, W.replace("interface-name=wlo1\n", "")); assert!(loose(&l).is_none(), "once"); assert!(loose(&W.replace("type=wifi", "type=ethernet")).is_none(), "a fixed address belongs to its socket");
    }
    #[test] fn on_the_disk() {
        let r = std::env::temp_dir().join(format!("astra-nets-{}", std::process::id())); let d = r.join(HOME); let _ = fs::remove_dir_all(&r); fs::create_dir_all(&d).unwrap(); assert_eq!(free(&r), 0);
        fs::write(d.join("Casa.nmconnection"), W).unwrap(); fs::write(d.join("other.bak"), W).unwrap(); assert_eq!(free(&r), 1); assert_eq!(free(&r), 0); let p = d.join("Casa.nmconnection");
        assert!(!fs::read_to_string(&p).unwrap().contains("wlo1")); assert_eq!(fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600); assert_eq!(fs::read_dir(&d).unwrap().count(), 2); let _ = fs::remove_dir_all(&r);
    }
}
