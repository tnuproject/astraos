#!/usr/bin/env python3
"""Makes astraOS from Debian and our own programs, in steps (all of them:
tools/image.sh, and .github/workflows/build.yml):

    image/build.py deb      our own part as a package: build/image/astraos_V_ARCH.deb
    image/debian/root.sh    Debian with it in it, as one file: root.sqfs, and the kernel
    image/build.py iso      the USB stick: astraOS-V.iso
    image/build.py bundle   what computers with astraOS on Linux take as an update
    image/build.py move     what computers with astraOS on FreeTNU take: it makes them Linux

The version comes from one place: Cargo.toml. ASTRA_ARCH=aarch64 makes the one
for 64-bit ARM (computers and virtual machines with UEFI).
"""
import argparse, glob, hashlib, io, json, os, re, shutil, subprocess, sys, tarfile, time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
ARCH = os.environ.get("ASTRA_ARCH", "x86_64")
PC = ARCH == "x86_64"
if not PC and ARCH != "aarch64": sys.exit(f"ASTRA_ARCH={ARCH}?")
DEB = "amd64" if PC else "arm64"
SUFFIX = "" if PC else "-" + ARCH
OUT = os.path.join(ROOT, "build/image" + SUFFIX)
STAGE = os.path.join(OUT, "deb")
OURS = os.path.join(ROOT, f"target/{ARCH}-unknown-linux-musl/release")
DESKTOP = os.path.join(ROOT, f"target/{ARCH}-unknown-linux-gnu/release")
LIMINE = os.environ.get("LIMINE") or os.path.join(ROOT, "build/limine")
EFI = "BOOTX64.EFI" if PC else "BOOTAA64.EFI"
sys.path[:0] = [HERE]

VERSION = re.search(r'^version = "(\d+\.\d+)\.(\d+)"', open(ROOT + "/Cargo.toml").read(), re.M)
VERSION = VERSION[1] if VERSION[2] == "0" else f"{VERSION[1]}.{VERSION[2]}"
VERSION = os.environ.get("ASTRA_VERSION") or VERSION  # (only to try an update out)
SITE = open(ROOT + "/assets/site.txt").read().strip()
SOURCE = open(ROOT + "/assets/source.txt").read().strip()
# (has copies of the ISO and of what updates are made of, and is faster: tools/cdn.py)
MIRROR = open(ROOT + "/assets/mirror.txt").read().strip()
UPDATES = f"# where new versions of astraOS come from\nChannel=linux\nServer={SOURCE}/releases/latest/download\nMirror={MIRROR}\nAutoCheck=no\n"

def path(rel): return os.path.join(STAGE, rel)
def write(rel, text, mode=0o644):
    p = path(rel); os.makedirs(os.path.dirname(p), exist_ok=True)
    if os.path.lexists(p): os.remove(p)
    with open(p, "wb" if isinstance(text, bytes) else "w") as f: f.write(text)
    os.chmod(p, mode)
def read(rel): return open(path(rel)).read()
def link(to, rel):
    p = path(rel); os.makedirs(os.path.dirname(p), exist_ok=True)
    if os.path.lexists(p): os.remove(p)
    os.symlink(to, p)
def packages():
    """What of Debian the system is made of (debian/packages.txt), for this kind of processor."""
    v = []
    for l in open(HERE + "/debian/packages.txt"):
        l = l.split("#")[0].strip(); m = re.match(r"(amd64|arm64):(.*)", l)
        if m: l = m[2] if m[1] == DEB else ""
        v += l.split()
    return v

def licences():
    """Everything in the system that is not ours, and under what terms."""
    o = ["astraOS contains programs by many others. This is what they are called, who", "keeps them and under which licence they are. Their sources:", f"{SITE}/licences", ""]
    o += ["The programs of Debian: /usr/share/doc/NAME/copyright on each computer, and", "https://sources.debian.org for what they are made from. The kernel is Linux", "(GPL-2.0), as Debian builds it.", "", "The other kernel, FreeTNU (BSD-2-Clause), its drivers and the firmware that goes with", "them: /usr/share/doc/astraos/freetnu, https://github.com/tnuproject/freetnu", ""]
    r = subprocess.run(["cargo", "metadata", "--format-version", "1", "--offline", "--locked", "--filter-platform", ARCH + "-unknown-linux-musl"], capture_output=True, text=True, cwd=ROOT)
    if r.returncode: sys.exit("cargo metadata: " + r.stderr.strip()[-400:])
    import json
    o += ["", "Libraries within our own programs", ""]
    for p in sorted(json.loads(r.stdout)["packages"], key=lambda p: p["name"]):
        if p.get("source"): o.append(f"{p['name']} {p['version']}\n    {p.get('license') or 'see its sources'}\n    {p.get('repository') or ''}")
    o += ["", "What Miria is made of", "", "llama.cpp\n    MIT\n    https://github.com/ggml-org/llama.cpp", "whisper.cpp\n    MIT\n    https://github.com/ggml-org/whisper.cpp", "(a program of its own, for chess; it is not changed)", "Stockfish 11\n    GPL-3.0\n    https://github.com/official-stockfish/Stockfish/tree/sf_11", "The names of openings, puzzles of chess\n    CC0-1.0\n    https://github.com/lichess-org/chess-openings https://database.lichess.org", "(fetched when wanted)", "Qwen 3.5\n    Apache-2.0\n    https://huggingface.co/Qwen", "Whisper\n    MIT\n    https://github.com/openai/whisper", "Piper\n    MIT, with eSpeak NG (GPL-3.0-or-later)\n    https://github.com/rhasspy/piper", "Voices: LJ Speech (public domain), Paola, DaveFX, Thorsten, Faber (CC0), SIWIS (CC BY 4.0)\n    https://huggingface.co/rhasspy/piper-voices", "", "Pictures and letters", "", "Phosphor Icons\n    MIT\n    https://phosphoricons.com"]
    o += [f"{n}\n    OFL-1.1\n    {u}" for n, u, _ in (l.strip().split(" | ") for l in open(ROOT + "/assets/fonts/SOURCES.txt") if l.strip())]
    return "\n".join(o) + "\n"

def pack_apps():
    """Our apps, packed anew each time and signed with the key they keep (an app
    in the Market with another key would not count as the same)."""
    import json
    have = set(os.listdir(ROOT + "/assets/icons/png"))
    for f in glob.glob(ROOT + "/apps/*/app.json"):
        i = json.load(open(f))["icon"]
        if "." not in i and i + ".png" not in have: sys.exit(f"{f}: there is no icon {i}")
    key = ROOT + "/keys/astraos-apps.key"
    if not os.path.exists(key): key = ROOT + "/build/stub.key"; print("  warning: keys/astraos-apps.key is missing: the apps are signed for trying out only")
    to = ROOT + "/build/apps"; shutil.rmtree(to, ignore_errors=True)
    subprocess.run([ROOT + "/tools/apps.sh", to, key], check=True)
    return sorted(glob.glob(to + "/*.apkg"))


def deb():
    """Everything that is ours, as one package of Debian. Its new versions are what
    an update brings; what it depends on comes from Debian."""
    ours = pack_apps(); shutil.rmtree(STAGE, ignore_errors=True)
    for n, d in [("sysboard", DESKTOP), ("astrad", OURS), ("astra-link", OURS), ("astra-run", OURS), ("astra-guest", OURS), ("astra-init", OURS), ("astra-update", OURS)]:
        if not os.path.exists(f"{d}/{n}"): sys.exit(f"{d}/{n} is not built: tools/build.sh")
        write(f"System/Core/{n}", open(f"{d}/{n}", "rb").read(), 0o755)
    # what Miria thinks and listens with (tools/miria.sh)
    for l in ["v2", "v3", "v4"] if PC else ["a80", "a82"]:
        for n in ["llama-server", "whisper-cli"]:
            f = f"{ROOT}/build/miria/{l}/{n}"
            if not os.path.exists(f): sys.exit("Miria has no engine: sh tools/miria.sh")
            write(f"System/Core/miria/{l}/{n}", open(f, "rb").read(), 0o755)
    # what looks at games of chess (the same)
    f = f"{ROOT}/build/miria/{'v2' if PC else 'a80'}/stockfish"
    if not os.path.exists(f): sys.exit("There is no Stockfish: sh tools/miria.sh")
    write("System/Core/stockfish", open(f, "rb").read(), 0o755)
    shutil.copytree(ROOT + "/assets", path("System/Library/Astra"), dirs_exist_ok=True, ignore=shutil.ignore_patterns(".DS_Store", "*.svg", "release", "legal", "site.txt", "source.txt", "mirror.txt", "licences.json"))
    write("System/Library/Astra/site", SITE + "\n")
    write("System/Library/Astra/linux/packs.json", json.dumps([p for p in json.loads(read("System/Library/Astra/linux/packs.json")) if p.get("only", ARCH) == ARCH], ensure_ascii=False))
    # our letters, for the browser and the programs of Linux too; the large ones lie only there
    f = path("usr/share/fonts/astra"); os.makedirs(f, exist_ok=True); shutil.move(path("System/Library/Astra/fonts/more"), f + "/more")
    for x in glob.glob(ROOT + "/assets/fonts/*.ttf"):
        if not os.path.basename(x).startswith("Noto"): shutil.copyfile(x, f + "/" + os.path.basename(x))
    # the clothes of the browser: its own pages and looks, and how its engine behaves
    b, e = ROOT + "/apps/browser/src/", "usr/lib/firefox-esr/"
    for f, to in [("chrome.css", "System/Library/Astra/browser/chrome.css"), ("start.html", "System/Library/Astra/browser/start.html"), ("planet.cfg", e + "planet.cfg"), ("autoconfig.js", e + "defaults/pref/autoconfig.js"), ("policies.json", e + "distribution/policies.json")]: write(to, open(b + f).read())
    # how it starts from a disk (crates/init/src/boot.rs and astrad/src/install.rs put this there)
    b = path("System/Library/Astra/boot"); os.makedirs(b, exist_ok=True); pics = art()
    for f in ["start.png", "start.splash", "art"]: shutil.copyfile(f"{pics}/{f}", f"{b}/{f}")
    chooser(b + "/startup.efi"); write("System/Library/Astra/boot/limine.conf", limine("root=PARTUUID=@ROOT@ ro " + OPTIONS + " @MORE@"))
    for f in ([EFI, "BOOTIA32.EFI", "limine-bios.sys", "limine"] if PC else [EFI]): write("usr/share/limine/" + f, open(f"{LIMINE}/{f}", "rb").read(), 0o755 if f == "limine" else 0o644)
    for f in ours: write("System/Applications/" + os.path.basename(f), open(f, "rb").read())
    import icons; icons.put(ROOT + "/assets/icons/png", path("usr/share/icons/Astra"))
    for d in ["/root", "/debian/root"]: shutil.copytree(HERE + d, STAGE, dirs_exist_ok=True, symlinks=True, ignore=shutil.ignore_patterns(".DS_Store"))
    for q in glob.glob(f"{ROOT}/build/qt{SUFFIX}/*/libqastra.so"): v = os.path.basename(os.path.dirname(q)); write(f"usr/lib/{ARCH}-linux-gnu/{v}/plugins/styles/libqastra.so", open(q, "rb").read())
    for n in ["init", "poweroff", "reboot", "halt", "shutdown", "telinit", "runlevel"]: link("/System/Core/astra-init", "usr/sbin/" + n)
    write("usr/bin/tpkg", open(OURS + "/tpkg", "rb").read(), 0o755)
    link("/System/Core/astra-init", "usr/local/bin/systemctl"); link("/System/Core/astra-init", "usr/local/sbin/service"); link("/System/Core/astra-update", "usr/sbin/astra-update")
    # who we are (the file of Debian is put aside: debian/preinst)
    write("usr/lib/os-release", f'NAME="astraOS"\nID=astraos\nID_LIKE=debian\nVERSION="{VERSION}"\nVERSION_ID={VERSION}\nVERSION_CODENAME=trixie\nPRETTY_NAME="astraOS {VERSION}"\nVARIANT_ID=astra\nHOME_URL="{SITE}"\nSUPPORT_URL="{SITE}"\nBUG_REPORT_URL="{SOURCE}/issues"\nBUILD_ID={time.strftime("%Y%m%d")}\n')
    write("etc/astra-update.conf", UPDATES); write("etc/astra-update/keys/astraos.pub", open(ROOT + "/assets/release/astraos.pub").read())
    write("usr/share/doc/astraos/LICENCES.txt", licences()); write("usr/share/doc/astraos/copyright", f"astraOS\nCopyright 2026 ryzen's tech!\nLicence: GPL-3.0-or-later (/usr/share/common-licenses/GPL-3)\nSources: {SOURCE}\nWhat it is made with: LICENCES.txt beside this file\n")
    if PC: freetnu()
    # the package itself
    size = sum(os.lstat(os.path.join(d, f)).st_size for d, _, l in os.walk(STAGE) for f in l) >> 10; etc = sorted(os.path.relpath(os.path.join(d, f), STAGE) for d, _, l in os.walk(path("etc")) for f in l)
    write("DEBIAN/control", f"""Package: astraos
Version: {VERSION}{os.environ.get("ASTRA_BUILD", "")}
Architecture: {DEB}
Maintainer: astraOS <{SOURCE}>
Section: metapackages
Priority: optional
Protected: yes
Installed-Size: {size}
Pre-Depends: base-files
Depends: {", ".join(packages())}
Conflicts: systemd-sysv, sysvinit-core, runit-init, zenity, kdialog
Replaces: systemd-sysv, sysvinit-core, runit-init, zenity, kdialog
Provides: zenity (= 4.1.90), kdialog (= 4:25.04), default-dbus-session-bus, dbus-session-bus
Homepage: {SITE}
Description: astraOS
 The desktop of astraOS, its apps, its init and how it starts.
""")
    write("DEBIAN/conffiles", "".join(f"/{f}\n" for f in etc))
    for n in ["preinst", "postinst", "triggers"]: write("DEBIAN/" + n, open(f"{HERE}/debian/{n}").read(), 0o644 if n == "triggers" else 0o755)
    to = f"{OUT}/astraos_{VERSION}_{DEB}.deb"; subprocess.run(["dpkg-deb", "--root-owner-group", "-Zzstd", "-z15", "--build", STAGE, to], check=True, stdout=subprocess.DEVNULL); print(f"{to} ({os.path.getsize(to) >> 20} MiB)")

def freetnu():
    """The kernel of FreeTNU with its drivers, beside Linux (crates/init/src/other.rs)."""
    f = f"{ROOT}/build/freetnu.tar.zst"; home = "System/Library/Astra/freetnu/"
    if not os.path.exists(f): sys.exit("There is no kernel of FreeTNU: sh tools/freetnu.sh")
    with subprocess.Popen(["zstd", "-dc", "--long=27", f], stdout=subprocess.PIPE) as z, tarfile.open(fileobj=z.stdout, mode="r|") as t:
        for m in t:
            to = {"tnu-btd": "System/Core/tnu-btd"}.get(m.name) or ("usr/share/doc/astraos/freetnu/" + m.name.removeprefix("licences/") if m.name.startswith("licences/") else home + m.name)
            if m.name.startswith("/") or ".." in m.name.split("/"): sys.exit(f"{f}: {m.name}?")
            if m.issym(): link(m.linkname, to)
            elif m.isfile(): write(to, t.extractfile(m).read(), 0o755 if m.name == "tnu-btd" else 0o644)

def chooser(to, of="startup.c", *more):
    """a program for the firmware out of the folder startup: what asks for the system where there are several (startup.c)"""
    if not shutil.which("zig"): sys.exit(f"zig is missing: it builds startup/{of}")
    subprocess.run(["zig", "cc", "-target", ARCH + "-uefi", "-O2", "-ffreestanding", "-fno-stack-protector", "-fshort-wchar", *(["-mno-red-zone"] if PC else []), "-nostdlib", "-Wall", "-Wextra", "-Wl,-e,EfiMain", *more, "-o", to, f"{ROOT}/startup/{of}"], check=True)
    for x in glob.glob(os.path.splitext(to)[0] + ".*"):
        if x != to: os.remove(x)

def fat(files, like):
    """A small volume (FAT12, 3 MB) for the firmware to start from, with `files` in EFI/BOOT. `like`: that of the
    boot loader, whose first sector says how it is laid out."""
    head = open(like, "rb").read(512); num = lambda at, n: int.from_bytes(head[at:at + n], "little")
    size, per, first, copies, names, sectors, long = (num(a, n) for a, n in [(11, 2), (13, 1), (14, 2), (16, 1), (17, 2), (19, 2), (22, 2)])
    if size != 512 or head[54:59] != b"FAT12": sys.exit(like + " is laid out in another way than expected")
    data = first + copies * long + names * 32 // 512; many = (sectors - data) // per; table = [0xff0, 0xfff]; body = b""
    def add(b):
        nonlocal body; n = max(1, -(-len(b) // (per * 512))); at = len(table)
        if at + n > many + 2: sys.exit("what the firmware starts is too large")
        table.extend([*range(at + 1, at + n), 0xfff]); body += b.ljust(n * per * 512, b"\0"); return at
    entry = lambda name, at, n=None: name.encode().ljust(11) + bytes([0x10 if n is None else 0x20]) + bytes(12) + (0x21).to_bytes(2, "little") + at.to_bytes(2, "little") + (n or 0).to_bytes(4, "little")
    short = lambda f: f.split(".")[0].ljust(8) + f.split(".")[1]
    # (a folder names itself and the one above: they come first, so their places are known)
    efi, boot = 2, 3; add(entry(".", efi) + entry("..", 0) + entry("BOOT", boot)); here = add(b""); inside = entry(".", boot) + entry("..", efi)
    for f, b in files.items(): inside += entry(short(f), add(b), len(b))
    body = body[:per * 512] + inside.ljust(per * 512, b"\0") + body[per * 1024:]; assert here == boot and len(inside) <= per * 512
    packed = bytearray(long * 512)
    for i, v in enumerate(table): at = i * 3 // 2; two = (int.from_bytes(packed[at:at + 2], "little") | (v << 4 if i & 1 else v)); packed[at:at + 2] = two.to_bytes(2, "little")
    return (head.ljust(first * 512, b"\0") + bytes(packed) * copies + entry("EFI", efi).ljust(names * 32, b"\0") + body).ljust(sectors * 512, b"\0")

def art():
    d = os.path.join(OUT, "art")
    subprocess.run(["cargo", "run", "-q", "--release", "-p", "gfx", "--example", "bootart", "--", d], cwd=ROOT, check=True)
    return d

LOOK = """timeout: 0
quiet: no
terse: yes
verbose: no
editor_enabled: no
interface_help_hidden: yes
interface_branding:
wallpaper: boot():/boot/limine/start.png
wallpaper_style: centered
backdrop: 000000
term_margin: 0
term_margin_gradient: 0
term_background: ff000000
term_background_bright: ff000000
term_foreground: 000000
term_foreground_bright: 000000
term_palette: 000000;000000;000000;000000;000000;000000;000000;000000
term_palette_bright: 000000;000000;000000;000000;000000;000000;000000;000000
"""
def limine(options, name="astraOS"):
    """The boot loader shows our picture and starts; its own words are black
    on black. In no place does it ask anything."""
    return LOOK + f"\n/{name}\n    protocol: linux\n    path: boot():/boot/astra/vmlinuz\n    module_path: boot():/boot/astra/initrd.img\n    cmdline: {options.strip()}\n"
# (preempt=full: what the person does comes before everything else)
OPTIONS = "quiet loglevel=0 rd.udev.log_level=3 vt.global_cursor_default=0 preempt=full panic=30"

def iso(more):
    r = os.path.join(OUT, "iso"); shutil.rmtree(r, ignore_errors=True)
    for d in ["boot/limine", "boot/astra", "EFI/BOOT", "astra"]: os.makedirs(os.path.join(r, d))
    for f, to in [("vmlinuz", "boot/astra/vmlinuz"), ("initrd.img", "boot/astra/initrd.img"), ("root.sqfs", "astra/root.sqfs")]: os.link(f"{OUT}/{f}", f"{r}/{to}")
    shutil.copyfile(art() + "/start.png", r + "/boot/limine/start.png"); open(r + "/boot/limine/limine.conf", "w").write(limine(f"boot=astra astra.live {OPTIONS} {more}"))
    for f in ["limine-bios.sys", "limine-bios-cd.bin"] if PC else []: shutil.copy(f"{LIMINE}/{f}", r + "/boot/limine/")
    for f in ["BOOTX64.EFI", "BOOTIA32.EFI"] if PC else [EFI]: shutil.copy(f"{LIMINE}/{f}", r + "/EFI/BOOT/")
    # (on a PC or a Mac our own program finds the drive, and has the boot loader in it: startup/find.c)
    if PC: chooser(f"{r}/EFI/BOOT/{EFI}", "find.c", f'-DLOADER="{LIMINE}/{EFI}"'); open(r + "/boot/limine/limine-uefi-cd.bin", "wb").write(fat({f: open(f"{r}/EFI/BOOT/{f}", "rb").read() for f in ["BOOTX64.EFI", "BOOTIA32.EFI"]}, LIMINE + "/limine-uefi-cd.bin"))
    else: shutil.copy(LIMINE + "/limine-uefi-cd.bin", r + "/boot/limine/")
    out = os.path.join(OUT, f"astraOS-{VERSION}{SUFFIX}.iso")
    subprocess.run(["xorriso", "-as", "mkisofs", "-R", "-r", "-J", "-V", "ASTRAOS", *(["-b", "boot/limine/limine-bios-cd.bin", "-no-emul-boot", "-boot-load-size", "4", "-boot-info-table", "-hfsplus", "-apm-block-size", "2048"] if PC else []),
                    "--efi-boot", "boot/limine/limine-uefi-cd.bin", "-efi-boot-part", "--efi-boot-image", "--protective-msdos-label", r, "-o", out], check=True, stderr=subprocess.DEVNULL)
    if PC: subprocess.run([LIMINE + "/limine", "bios-install", out], check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    n = os.path.getsize(out); print(f"{out} ({n >> 20} MiB)")
    if n >= 2 << 30: sys.exit("GitHub takes no file of 2 GiB or more")

def notes():
    f = f"{ROOT}/docs/releases/{VERSION}.txt"; return open(f).read().strip().replace("\n", "\\n") if os.path.exists(f) else f"astraOS {VERSION}"

def bundle(more):
    """What astra-update takes (crates/update): our package, and others of ours
    that have changed (--with). The rest comes from Debian while it is laid out."""
    out = os.path.join(OUT, f"astraOS-{VERSION}{SUFFIX}.astraup")
    with tarfile.open(out, "w", format=tarfile.GNU_FORMAT) as t:
        for f in [f"{OUT}/astraos_{VERSION}_{DEB}.deb", *more]: t.add(f, os.path.basename(f), filter=lambda i: (setattr(i, "uid", 0), setattr(i, "gid", 0), setattr(i, "uname", "root"), setattr(i, "gname", "root"), i)[-1])
    print(f"{out} ({os.path.getsize(out) >> 20} MiB)")

def move():
    """What the astraOS of before takes, whose kernel was FreeTNU: a small bundle
    in the form its updater knows, with a program that fetches the image of this
    version and gets the disk ready for it (crates/move)."""
    import gzip
    iso = os.path.join(OUT, f"astraOS-{VERSION}{SUFFIX}.iso"); h = hashlib.sha256(); f = open(iso, "rb")
    while b := f.read(1 << 22): h.update(b)
    tag = os.environ.get("ASTRA_TAG") or "v" + VERSION; room = int(open(OUT + "/root.size").read()) << 20
    what = "".join(f"{k}={v}\n" for k, v in [("version", VERSION), ("file", os.path.basename(iso)), ("size", os.path.getsize(iso)), ("sum", h.hexdigest()), ("room", room)] + [("from", u) for u in (os.environ["ASTRA_FROM"].split() if "ASTRA_FROM" in os.environ else [MIRROR, f"{SOURCE}/releases/download/{tag}", f"{SOURCE}/releases/latest/download"])])
    # (this once there is a choice, for three seconds: astra-move writes what was started before under it)
    look = LOOK.replace("timeout: 0", "timeout: 3").replace("interface_branding:", "interface_branding: astraOS").replace("term_foreground: 000000", "term_foreground: aaaaaa").replace("term_foreground_bright: 000000", "term_foreground_bright: ffffff").replace(";000000\nterm_palette_bright", ";aaaaaa\nterm_palette_bright")
    look += f"\n/astraOS\n    protocol: linux\n    path: boot():/boot/astra/vmlinuz\n    module_path: boot():/boot/astra/initrd.img\n    cmdline: root=PARTUUID=@ROOT@ ro {OPTIONS}\n"
    now = int(time.time()); out = os.path.join(OUT, f"astraOS-{VERSION}{SUFFIX}.tnuup")
    with gzip.open(out, "wb", compresslevel=9) as z, tarfile.open(fileobj=z, mode="w|", format=tarfile.GNU_FORMAT) as t:
        def put(name, data, mode=0o644): i = tarfile.TarInfo(name); i.size = len(data); i.mode = mode; i.mtime = now; t.addfile(i, io.BytesIO(data if isinstance(data, bytes) else data.encode()))
        put("UPDATE/manifest", f"Version: {VERSION}\nCodename: \nReleased: {time.strftime('%Y-%m-%d', time.gmtime(now))}\n{'' if PC else f'Architecture: {ARCH}' + chr(10)}Notes: {notes()}\n")
        put("UPDATE/post-update", "exec /System/Core/astra-move $PPID\n", 0o755)
        put("system/System/Core/astra-move", open(OURS + "/astra-move", "rb").read(), 0o755); put("system/System/Library/Astra/move/what", what); put("system/System/Library/Astra/move/limine.conf", look)
    print(what + f"{out} ({os.path.getsize(out) >> 10} KiB)")

if __name__ == "__main__":
    ap = argparse.ArgumentParser(); ap.add_argument("what", choices=["deb", "iso", "bundle", "move", "packages", "version"]); ap.add_argument("--options", default=""); ap.add_argument("--with", dest="more", nargs="*", default=[]); a = ap.parse_args(); os.makedirs(OUT, exist_ok=True)
    {"deb": deb, "iso": lambda: iso(a.options), "bundle": lambda: bundle(a.more), "move": move, "packages": lambda: print(" ".join(packages())), "version": lambda: print(VERSION)}[a.what]()
