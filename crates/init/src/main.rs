//! astra-init: what the kernel starts, and what ends the system again.
//!
//! As number one it prepares the ground (one.rs), starts the services and the
//! desktop, and looks after them. Under its other names (poweroff, reboot,
//! halt, shutdown, runlevel, service, systemctl) it asks number one for something.
//! `astra-init splash | live | move | kernel | other`: parts of the start
//! (early.rs, boot.rs, other.rs).
mod one;
use ground::{boot, early};

fn main() {
    let v: Vec<String> = std::env::args().collect(); let me = v[0].rsplit('/').next().unwrap_or("").to_string(); let a: Vec<&str> = v[1..].iter().map(|s| s.as_str()).collect();
    if std::process::id() == 1 { one::first(); }
    let end = match me.as_str() {
        "poweroff" | "halt" | "reboot" | "shutdown" | "telinit" | "init" | "runlevel" | "systemctl" | "service" | "invoke-rc.d" => one::ask(&me, &a),
        _ => match a[..] {
            ["splash", at] => { ground::splash::run(at); 0 } ["splash-last", at] => { one::last_picture(at); 0 } ["tell", ref w @ ..] => { ground::splash::tell(&w.join(" ")); 0 }
            ["base"] => { print!("{}", ground::base::tell(std::path::Path::new("/"))); 0 } ["base", "ready"] => match ground::base::ready(std::path::Path::new("/")) { Ok(()) => 0, Err(e) => { eprintln!("{e}"); 1 } }
            ["live", root] => early::live(root), ["move", root] => early::moves(root), ["kernel", ..] => boot::kernel(), ["other"] => { print!("{}", ground::other::tell()); 0 } ["other", "watch"] => ground::other::watch(), ["other", w @ ("keep" | "back")] => ground::other::said(w == "keep"), ["other", w] => ground::other::want(w),
            // (what answers as org.bluez)
            ["bluetooth"] => { use std::os::unix::process::CommandExt; let p = if ground::other::runs() { "/System/Core/tnu-btd" } else { "/usr/libexec/bluetooth/bluetoothd" }; eprintln!("{p}: {}", std::process::Command::new(p).exec()); 1 } ["want", ref w @ ..] => one::want(w),
            [ref w @ ..] if !w.is_empty() => one::ask("systemctl", w), _ => { eprintln!("astra-init status | start | stop | restart NAME"); 2 }
        }
    }; std::process::exit(end);
}
