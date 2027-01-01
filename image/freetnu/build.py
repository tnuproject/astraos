#!/usr/bin/env python3
"""The other base of astraOS: a complete system of FreeTNU with our desktop in
it, as one file that computers fetch when somebody chooses it (crates/base).

    image/freetnu/build.py DEB OUT

DEB is our own package, laid out (build/image/deb, or its data.tar.zst): what is
in it is the same for both bases, but for what only Debian needs. Everything else
is FreeTNU's: its own programs, and packages of universev2 (packages.txt).

Needs a checkout of FreeTNU in ./freetnu (FREETNU=path) with its programs built,
or with FREETNU_ISO=FreeTNU-V-x86_64-minimal.iso the programs of a released one.
"""
import glob, hashlib, io, json, os, re, shutil, subprocess, sys, tarfile, time, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
FREETNU = os.path.abspath(os.environ.get("FREETNU") or ROOT + "/freetnu")
os.environ.update(FREETNU_EDITION="minimal", FREETNU_ARCH="x86_64")
if "FREETNU_VERSION" not in os.environ: os.environ["FREETNU_VERSION"] = re.search(r"\bV=(\S+)", open(ROOT + "/tools/freetnu.sh").read())[1]
sys.path[:0] = [FREETNU + "/tools"]
import build_rootfs as base

AGENT = "Mozilla/5.0 (compatible; build-script)"
UNIVERSE = "https://github.com/tnuproject/universev2/releases/download/"
CACHE = os.environ.get("ASTRA_UNIVERSE") or ROOT + "/build/universe"
# of FreeTNU, and not for us: its consoles, its own updates, its installer, the starting of its services
GONE = ["etc/bootd/services", "etc/tnu-update", "etc/tnu-update.conf", "usr/share/applications/freetnu-installer.desktop", "home/liveuser", "etc/freetnu", "lib/modules/freetnu"]
# of our package, and only for Debian
DEBIAN = ["DEBIAN", "etc/apt", "etc/dpkg", "etc/initramfs", "etc/initramfs-tools", "etc/kernel", "etc/modprobe.d", "etc/tpkg", "etc/elogind", "usr/bin/tpkg", "usr/sbin/policy-rc.d", "usr/share/initramfs-tools", "usr/lib/udev", "etc/polkit-1",
          "System/Library/Astra/services"]
MOVED = {"usr/lib/firefox-esr": "usr/lib/firefox", "usr/lib/x86_64-linux-gnu/qt5": "usr/lib/qt", "usr/lib/x86_64-linux-gnu/qt6": "usr/lib/qt6"}
# accounts of servers, and the groups that stand for a right (as on Debian: image/debian/postinst)
GROUPS = {"netdev": 105, "bluetooth": 106, "plugdev": 107, "lpadmin": 108, "scanner": 109, "kvm": 110, "render": 111, "users": 100, "dialout": 20, "cdrom": 24}

def path(rel): return os.path.join(base.STAGE, rel)
def read(rel): return open(path(rel)).read()
def write(rel, text, mode=0o644):
    p = path(base.place(rel)); os.makedirs(os.path.dirname(p), exist_ok=True)
    if os.path.lexists(p): os.remove(p)
    with open(p, "wb" if isinstance(text, bytes) else "w") as f: f.write(text)
    os.chmod(p, mode)
def link(to, rel):
    p = path(base.place(rel)); os.makedirs(os.path.dirname(p), exist_ok=True)
    if os.path.lexists(p): os.remove(p)
    os.symlink(to, p)
def packages(): return [p for l in open(HERE + "/packages.txt") for p in l.split("#")[0].split()]

def universe():
    """The packages, each with the sum that the signed index has for it."""
    idx = base.parse_index(open(f"{base.UNIVERSE}/dists/glibc/Packages").read()); want = packages(); no = [n for n in want if n not in idx]
    if no: print("  not in universev2:", " ".join(no))
    have = base.UNIVERSE_OUT; names = base.closure([n for n in want if n in idx] + base.BASE_PKGS, idx); got = 0
    for n in names:
        f = idx[n]["Filename"]; to = f"{CACHE}/{f}"; os.makedirs(os.path.dirname(to), exist_ok=True); good = lambda p: os.path.exists(p) and hashlib.sha256(open(p, "rb").read()).hexdigest() == idx[n]["SHA256"]
        if good(to): continue
        if good(f"{have}/{f}"): shutil.copyfile(f"{have}/{f}", to); continue
        for turn in range(4):
            try:
                with urllib.request.urlopen(urllib.request.Request(UNIVERSE + f, headers={"User-Agent": AGENT}), timeout=60) as r: open(to, "wb").write(r.read())
                break
            except OSError as e:
                if turn == 3: sys.exit(f"{f}: {e}")
                time.sleep(3 << turn)
        if not good(to): os.remove(to); sys.exit(f"{f} is not what the index says")
        got += 1
    print(f"packages: {len(names)}, {got} of them fetched"); base.UNIVERSE_OUT = CACHE; return idx

def deb(d):
    """What is ours, from the package for Debian."""
    if os.path.isfile(d): z = subprocess.Popen(["zstd", "-dc", "--long=27", d], stdout=subprocess.PIPE); t = tarfile.open(fileobj=z.stdout, mode="r|"); each = ((m.name.removeprefix("./").rstrip("/"), m.mode & 0o777, m.linkname if m.issym() else None, (lambda m=m: t.extractfile(m).read()) if m.isfile() else None) for m in t)
    else: each = ((os.path.relpath(os.path.join(a, f), d), os.lstat(os.path.join(a, f)).st_mode & 0o777, os.readlink(os.path.join(a, f)) if os.path.islink(os.path.join(a, f)) else None, (lambda p=os.path.join(a, f): open(p, "rb").read())) for a, ds, fs in os.walk(d) for f in fs + [x for x in ds if os.path.islink(os.path.join(a, x))])
    for rel, mode, to, data in each:
        if not rel or any(rel == x or rel.startswith(x + "/") for x in DEBIAN): continue
        for a, b in MOVED.items():
            if rel.startswith(a + "/"): rel = b + rel[len(a):]
        if to is not None: link(to, rel)
        elif data is not None: write(rel, data(), mode)

def dress(source):
    for n in GONE:
        p = path(base.place(n))
        if os.path.isdir(p) and not os.path.islink(p): shutil.rmtree(p)
        elif os.path.lexists(p): os.remove(p)
    deb(source); shutil.copytree(HERE + "/root", base.STAGE, dirs_exist_ok=True, symlinks=True)
    # the names of a service program of ours come before those of FreeTNU
    for n in ["init", "poweroff", "reboot", "halt", "shutdown", "telinit", "runlevel"]: link("/System/Core/astra-init", "usr/sbin/" + n)
    v = re.search(r"^Version=(\d+)([\d.]*)$", read("usr/lib/firefox/application.ini"), re.M); write("System/Library/Astra/browser/engine.js", f'engine["{v[1]}"] = "{v[1]}{v[2]}";\n')
    # who we are
    t = read("usr/lib/os-release"); t = re.sub(r"(?m)^ID_LIKE=.*$", "ID_LIKE=freetnu", t); t = re.sub(r"(?m)^VERSION_CODENAME=.*\n", "", t)
    write("usr/lib/os-release", t); write("etc/os-release", t)
    write("etc/hostname", "astra\n"); write("etc/issue", ""); write("etc/motd", "")
    write("etc/hosts", "127.0.0.1\tlocalhost\n127.0.1.1\tastra\n::1\tlocalhost ip6-localhost ip6-loopback\n")
    link("../lib/fprintd", "usr/libexec/fprintd")
    link("/run/NetworkManager/resolv.conf", "etc/resolv.conf"); write("etc/machine-id", "")
    # nobody is here yet, and nobody can sign in as root
    write("etc/passwd", "".join(l + "\n" for l in read("etc/passwd").splitlines() if l.split(":")[0] not in ("liveuser", "sddm")))
    g = [l.split(":") for l in read("etc/group").splitlines() if l.split(":")[0] not in ("liveuser", "sddm")]
    for l in g: l[3] = ",".join(u for u in l[3].split(",") if u not in ("liveuser", "sddm"))
    for n, i in GROUPS.items():
        if any(l[0] == n for l in g): continue
        while any(l[2] == str(i) for l in g): i += 200
        g.append([n, "x", str(i), ""])
    write("etc/group", "".join(":".join(l) + "\n" for l in g))
    people = [l.split(":")[0] for l in read("etc/passwd").splitlines()]; write("etc/shadow", "".join(f"{n}:!:{base.DAY}:0:99999:7:::\n" for n in people), 0o600)
    write("etc/fstab", "# written when astraOS changes its base\n")
    # (the offline packages are on FreeTNU's own images only)
    write("etc/tpkg/sources.list", re.sub(r"\n# Offline packages[^\n]*\nrepo local [^\n]*\n", "\n", read("etc/tpkg/sources.list")))
    write("etc/astra-update.conf", re.sub(r"(?m)^Channel=.*$", "Channel=freetnu", read("etc/astra-update.conf")))
    # what belongs to the system (an update installs what is new in this list), and what is only needed by it
    write("usr/share/freetnu/profiles/astra.profile", f"name=astraOS\nvariant_id=astra\npackages={' '.join(packages())}\n")
    write("usr/share/doc/astraos/BASE.txt", f"FreeTNU {os.environ['FREETNU_VERSION']} (BSD-2-Clause) https://github.com/tnuproject/freetnu\nIts packages come from CachyOS and Arch Linux: /var/tpkg/installed says which, and under what licence each one is.\n")
    for d in ["apps", "var/lib/astra", "etc/astra", "var/log/astra", "var/lib/flatpak/overrides", "boot"]: os.makedirs(path(d), exist_ok=True)
    write("var/lib/flatpak/overrides/global", "[Context]\nfilesystems=xdg-config/gtk-3.0:ro;xdg-config/gtk-4.0:ro;\n")
    for t in ["Astra", "Astra-dark"]: link(f"/usr/share/themes/{t}/gtk-3.0", f"var/lib/flatpak/extension/org.gtk.Gtk3theme.{t}/x86_64/3.22")

def released(iso):
    """FreeTNU's own programs from a released image instead of ones built here."""
    d = ROOT + "/build/freetnu-iso"; shutil.rmtree(d, ignore_errors=True); os.makedirs(d + "/r")
    subprocess.run(["xorriso", "-osirrox", "on", "-indev", iso, "-extract", "/boot/initrd.tar", d + "/initrd"], check=True, stderr=subprocess.DEVNULL)
    subprocess.run(["tar", "-xf", d + "/initrd", "-C", d + "/r"], check=False, stderr=subprocess.DEVNULL); was = base.install
    def install(src, dst, mode=0o755):
        f = f"{d}/r/" + base.place(os.path.relpath(dst, base.STAGE))
        if not os.path.isfile(f): return was(src, dst, mode)
        os.makedirs(os.path.dirname(dst), exist_ok=True); shutil.copyfile(f, dst); os.chmod(dst, mode)
    base.install = install

if __name__ == "__main__":
    source, out = sys.argv[1:3]; os.makedirs(out, exist_ok=True); version = re.search(r"(?m)^VERSION_ID=(.*)$", "")
    idx = universe()
    if "FREETNU_ISO" in os.environ: released(os.environ["FREETNU_ISO"])
    base.STAGE, base.OUT, base.DESKTOP, base.SERVER = out + "/root", out + "/base.tar", False, True
    base.SERVER_PKGS, base.OFFLINE_PKGS, base.build_repo = packages(), [], lambda: idx
    base.desktop_config = lambda: base.hardlink(f"{base.STAGE}/usr/bin/tnu-auth", f"{base.STAGE}/usr/libexec/tnu-checkpass")
    base.edition_config = lambda idx: None
    base.stamp_version = lambda: dress(source)
    base.main()
    v = re.search(r"(?m)^VERSION_ID=(.*)$", read("usr/lib/os-release"))[1]; to = f"{out}/astraOS-{v}-freetnu.astraup"
    size = sum(os.lstat(os.path.join(d, f)).st_size for d, _, l in os.walk(base.STAGE) for f in l)
    subprocess.run(["zstd", "-q", "-f", "-T0", "--long=27", "-" + os.environ.get("LEVEL", "15"), base.OUT, "-o", to], check=True); os.remove(base.OUT)
    open(out + "/base.size", "w").write(f"{size}\n"); print(f"{to} ({os.path.getsize(to) >> 20} MiB, {size >> 20} MiB laid out)")
