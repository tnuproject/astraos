//! What the system says of itself. astraOS has two bases, Debian with Linux and FreeTNU, and which of them runs can
//! change with every start: so /etc/os-release and the page of fastfetch are written at every start, for the one
//! that runs. (What does not change, as the number of the version, comes from /usr/lib/os-release of our package.)
use crate::{other, text};
use std::fs;
use std::path::Path;

/// The first line of files that are ours to write: what somebody has made their own stays as it is.
const OURS: &str = "made by astraOS at every start";

#[derive(Clone, PartialEq, Debug)]
pub struct Base { pub free: bool, pub version: String }
impl Base {
    /// The one that runs.
    pub fn now(root: &Path) -> Base {
        let n = |t: String| t.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect::<String>().trim_matches('.').to_string();
        if other::runs() { Base { free: true, version: n(text(root.join(other::HOME).join("version"))) } } else { Base { free: false, version: n(text("/proc/sys/kernel/osrelease")) } }
    }
    pub fn name(&self) -> String { let n = if self.free { "FreeTNU" } else { "Linux" }; if self.version.is_empty() { n.into() } else { format!("{n} {}", self.version) } }
}

/// os-release with what runs. ID and ID_LIKE stay as the tree has them: they say whose packages are in it (Debian's, or FreeTNU's where the whole base is changed).
pub fn release(t: &str, b: &Base) -> String {
    let mut o = String::new(); for l in t.lines().filter(|l| !["VARIANT=", "ASTRA_BASE="].iter().any(|k| l.starts_with(k))) {
        match l.strip_prefix("PRETTY_NAME=") { Some(n) => o.push_str(&format!("PRETTY_NAME=\"{} ({})\"", n.trim_matches('"'), b.name())), None => o.push_str(l) } o.push('\n');
    }
    o + &format!("VARIANT=\"{}\"\nASTRA_BASE={}\n", if b.free { "FreeTNU" } else { "Debian" }, if b.free { "freetnu" } else { "debian" })
}
/// The page of fastfetch: our logo or that of FreeTNU, and the base as a line of its own.
pub fn page(b: &Base, deb: &str) -> String {
    let logo = if b.free { r#"{ "type": "file", "source": "/System/Library/Astra/fastfetch/freetnu.txt", "color": { "1": "38;2;125;207;255", "2": "38;2;111;148;248", "3": "38;2;180;142;245", "4": "38;2;43;131;189", "5": "38;2;44;77;180", "6": "38;2;122;81;189" }, "padding": { "top": 1, "left": 1, "right": 3 } }"# } else { r#"{ "type": "file-raw", "source": "/System/Library/Astra/fastfetch/astraos.txt", "width": 34, "height": 17, "padding": { "top": 1, "left": 1, "right": 3 } }"# };
    let (keys, title) = if b.free { ("38;2;111;148;248", "38;2;125;207;255") } else { ("38;2;176;92;255", "38;2;255;92;170") }; let base = if b.free { format!("{} (experimental)", b.name()) } else if deb.is_empty() { "Debian".into() } else { format!("Debian {deb}") };
    let list = ["break", "title", "separator", "os", "", "host", "kernel", "uptime", "packages", "shell", "display", "de", "wm", "terminal", "cpu", "gpu", "memory", "disk", "battery", "poweradapter", "locale", "break", "colors"].iter().map(|m| if m.is_empty() { format!("    {{ \"type\": \"custom\", \"key\": \"Base\", \"format\": \"{base}\" }}") }
        // (FreeTNU calls itself Linux when a program asks, for the sake of those that look for that name)
        else if *m == "kernel" && b.free { format!("    {{ \"type\": \"custom\", \"key\": \"Kernel\", \"format\": \"{}\" }}", b.name()) } else { format!("    \"{m}\"") }).collect::<Vec<_>>().join(",\n");
    format!("// {OURS}; your own page is ~/.config/fastfetch/config.jsonc\n{{\n  \"logo\": {logo},\n  \"display\": {{ \"color\": {{ \"keys\": \"{keys}\", \"title\": \"{title}\" }} }},\n  \"modules\": [\n{list}\n  ]\n}}\n")
}
/// A whole file at once: whoever reads it meanwhile has the old one.
fn lay(to: &Path, t: &str) { if fs::read_to_string(to).is_ok_and(|o| o == t) && !to.is_symlink() { return; } let _ = fs::create_dir_all(to.parent().unwrap_or(Path::new("/"))); let n = to.with_extension("astra-new"); if fs::write(&n, t).is_ok() && fs::rename(&n, to).is_err() { let _ = fs::remove_file(&n); } }

/// At the start, as soon as the disk can be written; and when our package has been renewed.
pub fn write(root: &Path, b: &Base) {
    let t = fs::read_to_string(root.join("usr/lib/os-release")).unwrap_or_default(); if t.contains("ID=astraos") { lay(&root.join("etc/os-release"), &release(&t, b)); }
    let p = root.join("etc/xdg/fastfetch/config.jsonc"); if !p.exists() || fs::read_to_string(&p).is_ok_and(|t| t.lines().next().is_some_and(|l| l.contains(OURS))) { lay(&p, &page(b, &text(root.join("etc/debian_version")))); }
}

#[cfg(test)]
mod tests {
    use super::*;
    const T: &str = "NAME=\"astraOS\"\nID=astraos\nID_LIKE=debian\nVERSION_ID=27.3\nPRETTY_NAME=\"astraOS 27.3\"\nVARIANT_ID=astra\n";
    fn b(free: bool, v: &str) -> Base { Base { free, version: v.into() } }
    #[test] fn who_runs() {
        let f = release(T, &b(true, "1.0.1")); assert!(f.contains("PRETTY_NAME=\"astraOS 27.3 (FreeTNU 1.0.1)\"\n") && f.contains("VARIANT=\"FreeTNU\"\nASTRA_BASE=freetnu\n") && f.contains("ID=astraos\nID_LIKE=debian\nVERSION_ID=27.3\n"));
        let l = release(T, &b(false, "7.3.8")); assert!(l.contains("(Linux 7.3.8)\"") && l.contains("ASTRA_BASE=debian")); assert_eq!(release(&f, &b(true, "")).matches("VARIANT=").count(), 1);
    }
    #[test] fn a_page_is_json() { for x in [b(true, "1.0.1"), b(false, "7.3.8")] { let p = page(&x, "13.3"); let j = p.split_once('\n').unwrap().1; assert_eq!(j.matches('{').count(), j.matches('}').count()); assert!(!j.contains(",\n  ]") && j.contains(if x.free { "FreeTNU 1.0.1 (experimental)" } else { "\"Debian 13.3\"" })); } }
    #[test] fn what_is_laid_down() {
        let r = std::env::temp_dir().join(format!("astra-about-{}", std::process::id())); let _ = fs::remove_dir_all(&r); for d in ["usr/lib", "etc"] { fs::create_dir_all(r.join(d)).unwrap(); } fs::write(r.join("usr/lib/os-release"), T).unwrap(); std::os::unix::fs::symlink("../usr/lib/os-release", r.join("etc/os-release")).unwrap();
        write(&r, &b(true, "1.0.1")); assert!(!r.join("etc/os-release").is_symlink() && text(r.join("etc/os-release")).contains("FreeTNU")); assert_eq!(text(r.join("usr/lib/os-release")), T.trim());
        write(&r, &b(false, "7.3.8")); assert!(text(r.join("etc/os-release")).contains("(Linux 7.3.8)")); let p = r.join("etc/xdg/fastfetch/config.jsonc"); assert!(text(&p).contains("astraos.txt")); fs::write(&p, "{ }").unwrap(); write(&r, &b(true, "1.0.1")); assert_eq!(text(&p), "{ }"); let _ = fs::remove_dir_all(&r);
    }
}
