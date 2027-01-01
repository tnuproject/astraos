//! The same programs have other names with Debian and with FreeTNU (whose
//! packages are called as those of Arch and CachyOS). When the base changes,
//! what people had added comes back under the name that it has there.
use std::collections::BTreeSet;

/// Debian's name, and what it is there (several: all of them). Who is not here has the same name with both.
const T: &[(&str, &str)] = &[
    ("adb", "android-tools"), ("android-tools-adb", "android-tools"), ("fastboot", "android-tools"), ("apache2", "apache"), ("bind9-dnsutils", "bind"), ("dnsutils", "bind"), ("build-essential", "gcc make pkgconf"), ("cargo", "rust"), ("rustc", "rust"), ("default-jdk", "jdk-openjdk"), ("default-jre", "jre-openjdk"), ("docker.io", "docker"), ("fd-find", "fd"), ("firefox-esr", "firefox"), ("fonts-noto", "noto-fonts"), ("fonts-noto-cjk", "noto-fonts-cjk"), ("fonts-noto-color-emoji", "noto-fonts-emoji"), ("g++", "gcc"),
    ("golang", "go"), ("golang-go", "go"), ("libreoffice", "libreoffice-fresh"), ("lm-sensors", "lm_sensors"), ("lua5.4", "lua"), ("mariadb-server", "mariadb"), ("mariadb-client", "mariadb-clients"), ("neofetch", "fastfetch"), ("nfs-common", "nfs-utils"), ("ninja-build", "ninja"), ("openssh-server", "openssh"), ("openssh-client", "openssh"), ("ssh", "openssh"), ("p7zip-full", "7zip"), ("pandoc", "pandoc-cli"), ("php-cli", "php"), ("pkg-config", "pkgconf"), ("python3", "python"), ("python3-dev", "python"), ("python3-venv", "python"), ("python3-pip", "python-pip"),
    ("qemu-system-x86", "qemu-desktop"), ("redis-server", "valkey"), ("redis-tools", "valkey"), ("sane-utils", "sane"), ("sqlite3", "sqlite"), ("steam-installer", "steam"), ("texlive", "texlive-basic"), ("vim-tiny", "vim"), ("vim-nox", "vim"), ("wireshark", "wireshark-qt"), ("xz-utils", "xz"),
];
/// Both have them always, as a part of the system.
const OWN: [&str; 20] = ["astraos", "base-files", "gcc-14-base", "iproute2", "iputils-ping", "iputils", "kmod", "man-db", "net-tools", "openssl-provider-legacy", "procps", "protontnu", "sudo", "systemd", "tpkg", "traceroute", "udev", "usrmerge", "util-linux", "zstd"];

pub fn to_freetnu(n: &str) -> Vec<String> { let n = n.split(':').next().unwrap_or(n); T.iter().find(|t| t.0 == n).map_or(vec![n.to_string()], |t| t.1.split(' ').map(String::from).collect()) }
pub fn to_debian(n: &str) -> String { T.iter().find(|t| t.1 == n).map_or(n, |t| t.0).to_string() }

/// Of the packages that Debian has here (dpkg's `status`, and what apt has taken along by itself), those that somebody
/// asked for. What the system itself is made of came along, or is what every Debian has.
pub fn asked(status: &str, auto: &str) -> Vec<String> {
    let of = |p: &'static str| move |b: &'_ str| b.lines().find_map(|l| l.strip_prefix(p)).unwrap_or("").to_string(); let by: BTreeSet<String> = auto.split("\n\n").filter(|b| b.lines().any(|l| l == "Auto-Installed: 1")).map(of("Package: ")).collect();
    status.split("\n\n").filter(|b| b.lines().any(|l| l == "Status: install ok installed") && !b.lines().any(|l| l == "Essential: yes") && !matches!(of("Priority: ")(b).as_str(), "required" | "important" | "standard")).map(of("Package: ")).filter(|n| !by.contains(n) && !n.starts_with("lib") && !n.starts_with("linux-") && !OWN.contains(&n.as_str())).collect()
}
/// The names for the other system, each once, without what it has already.
pub fn all(l: &[String], free: bool, has: &[&str]) -> Vec<String> { let s: BTreeSet<String> = l.iter().flat_map(|n| if free { to_freetnu(n) } else { vec![to_debian(n)] }).filter(|n| !OWN.contains(&n.as_str()) && !has.contains(&n.as_str())).collect(); s.into_iter().collect() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn names_change() {
        let p = |n: &str, pr: &str, more: &str| format!("Package: {n}\n{more}Status: install ok installed\nPriority: {pr}\n"); let st = [p("bash", "required", "Essential: yes\n"), p("fastfetch", "optional", ""), p("python3-pip", "optional", ""), p("htop", "optional", ""), p("libfoo1", "optional", ""), p("mpv", "optional", ""), p("build-essential", "optional", ""), p("g++", "optional", "")].join("\n");
        let l = asked(&st, "Package: mpv\nArchitecture: amd64\nAuto-Installed: 1\n"); assert_eq!(l, ["fastfetch", "python3-pip", "htop", "build-essential", "g++"]); assert_eq!(all(&l, true, &["fastfetch", "make"]), ["gcc", "htop", "pkgconf", "python-pip"]);
        assert_eq!(all(&["python-pip".into(), "7zip".into(), "htop".into(), "openssh".into()], false, &[]), ["htop", "openssh-server", "p7zip-full", "python3-pip"]);
    }
}
