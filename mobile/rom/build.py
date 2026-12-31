#!/usr/bin/env python3
"""astraOS Mobile, one image for every phone. Needs root (it mounts, and keeps the labels of SELinux):

    build.py ARCH BASE APKS OUT [--version 27.1.2] [--oem FOLDER]

(--oem: drivers in the image itself, for trying them out in a pretended phone.) BASE is what get.sh fetched, APKS holds app.apk (SysBoard) look.apk (values for Android) keys.apk (the dress of its keyboard)
and in apps/ those of the system (mobile/apps.py). Into OUT go
system.img (all of the system in one ext4 image, as a generic system image has it: system_ext and product are folders in it)
and rom.json (what it is). No drivers are in it: those of the phone come from its own vendor partition and from the packs
of mobile/drivers, laid at /oem.
"""
import json, os, re, shutil, subprocess, sys, pathlib, hashlib, zipfile

H = pathlib.Path(__file__).resolve().parent
P = pathlib.Path

def run(*a, **k):
    r = subprocess.run([str(x) for x in a], text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, **k)
    if r.returncode: print(r.stdout[-3000:]); sys.exit(f"{a[0]} failed")
    return r.stdout

def label(p, like="u:object_r:system_file:s0"):
    os.setxattr(p, "security.selinux", like.encode() + b"\0", follow_symlinks=False)

class Rom:
    def __init__(s, arch, base, apks, out, version, oem=None):
        s.oem = oem; s.arch, s.base, s.apks, s.out, s.version = arch, base, apks, out, version
        s.t = base / "tools/bin"; s.w = out / "work"; s.root = s.w / "root"
        s.info = json.load(open(H / "base.json"))

    def parts(s):
        """The partitions of the base, each as a folder that can be read."""
        s.w.mkdir(parents=True, exist_ok=True); raw = s.w / "super.raw"
        run(s.t / "simg2img", s.base / "img/super.img", raw)
        run(s.t / "lpunpack", "-p", "system_a", "-p", "system_ext_a", "-p", "product_a", raw, s.w)
        raw.unlink()
        for n in ("system", "system_ext", "product"):
            i = s.w / f"{n}_a.img"; d = s.w / n; d.mkdir(exist_ok=True); kind = run("blkid", "-o", "value", "-s", "TYPE", i).strip(); print(n, kind, i.stat().st_size >> 20, "MB")
            run("mount", "-t", kind, "-o", "loop,ro", i, d)

    def merge(s):
        """One tree: what were partitions of their own become folders of the system."""
        s.root.mkdir(exist_ok=True); run("cp", "-a", "--preserve=all", f"{s.w}/system/.", s.root)
        for n in ("system_ext", "product"):
            top, inner = s.root / n, s.root / "system" / n
            for p in (top, inner):
                if p.is_symlink(): p.unlink()
                elif p.is_dir(): p.rmdir()
            run("cp", "-a", "--preserve=all", s.w / n, inner); top.symlink_to(f"/system/{n}"); label(top)
        for n in ("product", "system_ext", "system"): run("umount", s.w / n); (s.w / f"{n}_a.img").unlink()

    # ---- what is laid into it
    def put(s, to, data, mode=0o644):
        p = s.root / to.lstrip("/"); new = []; q = p.parent
        while not q.exists(): new.append(q); q = q.parent
        for d in reversed(new): d.mkdir(); os.chmod(d, 0o755); label(d)
        if isinstance(data, (str, bytes)): p.write_bytes(data.encode() if isinstance(data, str) else data)
        else: shutil.copyfile(data, p)
        os.chmod(p, mode); os.chown(p, 0, 0); label(p)

    def drop(s, *names):
        """Apps of Android that ours stand for."""
        for n in names:
            for d in ("system/app", "system/priv-app", "system/system_ext/app", "system/system_ext/priv-app", "system/product/app", "system/product/priv-app"):
                p = s.root / d / n
                if p.is_dir(): shutil.rmtree(p); print("without", n)

    def manifest(s, apk):
        out = run(shutil.which("aapt2") or s.t / "aapt2", "dump", "permissions", apk); return re.findall(r"uses-permission: name='([^']+)'", out)

    def signed(s, apk):
        """With the keys of the base (everybody has them: good for trying out only)."""
        k = s.base / "tools/build/make/target/product/security"; o = s.w / apk.name; jar = next(s.base.glob("tools/**/apksigner.jar"), None)
        run("zipalign", "-f", "-P", "16", "4", apk, s.w / "a.apk"); cmd = ["java", "-jar", jar] if jar else ["apksigner"]
        run(*cmd, "sign", "--key", k / "platform.pk8", "--cert", k / "platform.x509.pem", "--out", o, s.w / "a.apk"); return o

    def ours(s):
        s.drop("Launcher3QuickStep", "Launcher3", "Launcher3QuickStepGo", "QuickSearchBox", "ThreadNetworkDemoApp", "Provision", "SetupWizard", "messaging", "EasterEgg", "PhotoTable", "BasicDreams", "Traceur", "LiveWallpapersPicker", "EyeDropper",
               # what the apps of astraOS are there for, or a page of the settings of ours
               "Browser2", "Calendar", "Camera2", "Contacts", "DeskClock", "Dialer", "DocumentsUI", "DownloadProviderUi", "Gallery2", "Music", "MusicFX", "HTMLViewer", "SoundPicker", "ThemePicker", "WallpaperCropper", "AvatarPicker", "Tag", "IntentResolver", "LatinIME",
               # and what a phone with astraOS does not offer
               "PrivateSpace", "DeviceAsWebcam", "DeviceDiagnostics", "DynamicSystemInstallationService")
        app, look, asks, beside, chat = (s.signed(s.apks / f"{n}.apk") for n in ("app", "look", "asks", "beside", "mechat"))
        # (with the signature that it has in the Market, when the apps come from there: a newer one takes its place)
        if (s.apks / "apps/mechat.apk").exists(): chat = s.apks / "apps/mechat.apk"
        have = {"it.astraos.sysboard": s.manifest(app), "it.astraos.beside": s.manifest(beside), "it.astraos.mechat": s.manifest(chat)}; print({k: len(v) for k, v in have.items()}, "permissions")
        s.put("/system/system_ext/priv-app/SysBoard/SysBoard.apk", app); s.put("/system/product/overlay/AstraLook/AstraLook.apk", look); s.put("/system/product/overlay/AstraAsks/AstraAsks.apk", asks)
        # MyAstra and PetalDrop have no face here (phone/app, "system"); MeChat is an app like others, that takes the account from the system
        s.put("/system/system_ext/priv-app/AstraBeside/AstraBeside.apk", beside); s.put("/system/product/app/MeChat/MeChat.apk", chat)
        # (its engine is packed in there; Android does not unpack what belongs to the system, but looks beside it)
        with zipfile.ZipFile(chat) as z:
            for n in z.namelist():
                m = re.fullmatch(r"lib/(arm64-v8a|x86_64)/(lib\w+\.so)", n)
                if m and m[1] == {"arm64": "arm64-v8a", "x86_64": "x86_64"}[s.arch]: s.put(f"/system/product/app/MeChat/lib/{s.arch}/{m[2]}", z.read(n))
        # what Miria thinks and hears with (tools/miria.sh), in more than one make: the quickest that fits is taken
        for l in {"arm64": ("a80", "a82"), "x86_64": ("v2", "v3")}[s.arch]:
            for n, to in (("llama-server", "mind"), ("whisper-cli", "ear")):
                f = s.apks / "miria" / l / n
                if f.exists(): s.put(f"/system/system_ext/bin/miria/{l}-{to}", f, 0o755)
                else: print("without", f)
        s.apps(have); s.sounds(); s.letters()
        s.put("/system/system_ext/etc/sysconfig/astra.xml", '<?xml version="1.0" encoding="utf-8"?>\n<!-- their lines stay open while the phone rests: no message goes through another company that could wake them -->\n<config>\n    <allow-in-power-save package="it.astraos.beside"/>\n    <allow-in-power-save package="it.astraos.mechat"/>\n</config>\n')
        line = lambda k, x="": f'        <permission name="{k}"{x}/>\n'
        s.put("/system/system_ext/etc/permissions/privapp-permissions-astra.xml", '<?xml version="1.0" encoding="utf-8"?>\n<permissions>\n' + "".join(f'    <privapp-permissions package="{n}">\n' + "".join(map(line, have[n])) + "    </privapp-permissions>\n" for n in ("it.astraos.sysboard", "it.astraos.beside")) + "</permissions>\n")
        # What a part of the system may do without a question. (Not the microphone: that is asked for. "fixed": it cannot be taken away, since the board would be blind.)
        ask = {"it.astraos.sysboard": (r"LOCATION|NEARBY|BLUETOOTH|READ_PHONE|READ_CALENDAR|READ_CONTACTS|READ_MEDIA|POST_NOTIF", "true"), "it.astraos.beside": (r"CONTACTS|CALL_LOG|PHONE_CALLS|CALL_PHONE|READ_PHONE_STATE|READ_MEDIA|POST_NOTIF", "false"), "it.astraos.mechat": (r"POST_NOTIF|READ_CONTACTS|SMS|MMS|WAP_PUSH|CELL_BROADCASTS|READ_PHONE", "false")}
        ask |= {f"it.astraos.{n}": (x + "|POST_NOTIF|READ_MEDIA_(IMAGES|VIDEO|AUDIO|VISUAL)", "false") for n, x in s.MAY.items() if f"it.astraos.{n}" in have}
        some = {n: [line(p, f' fixed="{x[1]}"') for p in have[n] if re.search(x[0], p)] for n, x in ask.items()}
        s.put("/system/system_ext/etc/default-permissions/default-permissions-astra.xml", '<?xml version="1.0" encoding="utf-8"?>\n<exceptions>\n' + "".join(f'    <exception package="{n}">\n' + "".join(v) + "    </exception>\n" for n, v in some.items()) + "</exceptions>\n")
        for f in sorted((H / "files").rglob("*")):
            if f.is_file(): s.put("/" + str(f.relative_to(H / "files")), f)
        for d in ("etc/displayconfig", "usr"): s.put(f"/system/product/{d}/.astra", "")
        if s.oem:
            p = s.root / "oem"
            if p.is_symlink(): p.unlink()
            for f in sorted(s.oem.rglob("*")):
                if f.is_file(): s.put("/oem/" + str(f.relative_to(s.oem)), f)
        s.put("/system/product/media/astra/wallpaper.png", H.parents[1] / "assets/wallpapers/wallpaper_dark.png")
        b = s.apks / "bootanimation.zip"
        if b.exists(): s.put("/system/product/media/bootanimation.zip", b)

    # what the apps of the system may do from the start: what they are for. (A third one asks, as every app does.)
    MAY = {"calls": "CONTACTS|CALL_LOG|CALL_PHONE|READ_PHONE|RECORD_AUDIO", "contacts": "CONTACTS|CALL_LOG|CALL_PHONE|READ_PHONE", "choose": "READ_CONTACTS", "calendar": "CALENDAR", "camera": "CAMERA|RECORD_AUDIO", "voice": "RECORD_AUDIO",
           "weather": "LOCATION", "maps": "LOCATION", "compass": "LOCATION", "cards": "CAMERA", "lens": "CAMERA", "clock": "ACCESS_COARSE_LOCATION|ACCESS_FINE_LOCATION", **{n: "NONE" for n in ("books", "browser", "calculator", "chess", "editor", "files", "mail", "music", "notes", "photos", "podcasts", "preview", "reminders", "steps", "stickies", "tips", "translate", "videos")}}

    def letters(s):
        """The letters of every app that brings none of its own: Inter, as in the apps of the computer. Poppins, in which SysBoard
        writes, is there by its name. (What Inter cannot write comes from the fonts of the base, as before.)"""
        f = H.parents[1] / "assets/fonts"; names = {400: "Regular", 500: "Medium", 600: "SemiBold", 700: "Bold"}
        for n in ("Inter.ttf", "Inter-Italic.ttf", *(f"Poppins-{x}.ttf" for x in names.values())): s.put(f"/system/fonts/{n}", f / n)
        s.put("/system/etc/astra-fonts-OFL.txt", "".join((f / f"{n}-OFL.txt").read_text() + "\n" for n in ("Inter", "Poppins")))
        one = lambda w, i: f'        <font weight="{w}" style="{"italic" if i else "normal"}">{"Inter-Italic" if i else "Inter"}.ttf\n          <axis tag="wght" stylevalue="{w}" />\n        </font>\n'
        ours = '<family name="sans-serif">\n' + "".join(one(w, i) for i in (0, 1) for w in range(100, 1000, 100)) + "    </family>\n" + '    <family name="poppins">\n' + "".join(f'        <font weight="{w}" style="normal">Poppins-{x}.ttf</font>\n' for w, x in names.items()) + "    </family>"
        for n in ("fonts.xml", "font_fallback.xml"):
            p = s.root / "system/etc" / n
            if not p.exists(): print("no", n); continue
            t, k = re.subn(r'<family name="sans-serif">.*?</family>', lambda _: ours, p.read_text(), count=1, flags=re.S)
            if k != 1: sys.exit(f"{n}: no place for our letters")
            p.write_text(t); print("letters:", n)  # (in place: it keeps its label)

    def apps(s, have):
        """The apps of the system, as they are in the Market: with the signature of their maker, so that a newer one from there
        takes their place. What they run on, and the letters and pictures they share, is there once (mobile/android/player)."""
        d = s.apks / "apps"; abi = {"arm64": "arm64-v8a", "x86_64": "x86_64"}[s.arch]
        if not d.is_dir(): sys.exit("no apps: mobile/apps.py makes them")
        with zipfile.ZipFile(s.apks / "player.apk") as z:
            lib = "/system/system_ext/lib64/libplayer.astra.so"; s.put(lib, z.read(f"lib/{abi}/libplayer.so")); label(s.root / lib.lstrip("/"), "u:object_r:system_lib_file:s0")
            for n in z.namelist():
                if n.startswith("assets/astra/") and not n.endswith("/"): s.put("/system/system_ext/etc/" + n.removeprefix("assets/"), z.read(n))
        s.put("/system/system_ext/etc/public.libraries-astra.txt", "libplayer.astra.so\n")
        for f in sorted(d.glob("*.apk")):
            if f.stem == "mechat": continue
            id = "it.astraos." + f.stem; have[id] = s.manifest(f); s.put(f"/system/product/app/Astra{f.stem.capitalize()}/Astra{f.stem.capitalize()}.apk", f)
        none = [n for n in s.MAY if f"it.astraos.{n}" not in have]
        if none: sys.exit(f"apps of the system that are missing: {none}")

    def sounds(s):
        """The system rings, clicks and calls as the computer does (sounds.rs); nothing of what was there stays."""
        d = s.apks / "sounds"
        if not (d / "ringtones/Astra.ogg").is_file(): sys.exit("no sounds: mobile/rom/sounds.sh makes them")
        for a in ["system/product/media/audio", "system/media/audio"]:
            q = s.root / a
            if q.is_dir(): print("sounds that go:", sum(1 for f in q.rglob("*") if f.is_file()), "in", a); shutil.rmtree(q)
        for f in sorted(d.rglob("*.ogg")): s.put(f"/system/product/media/audio/{f.relative_to(d)}", f)

    def props(s):
        p = s.root / "system/build.prop"; t = p.read_text(); v = s.version; n = s.info
        set_ = {"ro.build.display.id": f"astraOS {v} ({n['build']})"}
        for k, x in set_.items(): t = re.sub(rf"(?m)^{re.escape(k)}=.*$", f"{k}={x}", t)
        t += f"\n# astraOS\nro.astraos.version={v}\nro.astraos.base={n['build']}\nro.astraos.kind=mobile\nro.config.wallpaper=/product/media/astra/wallpaper.png\n# (what a pack of drivers says about its phone)\nimport /oem/oem.prop ro.astraos.*\n"
        p.write_text(t)
        # glass over apps (a notice, the loudness) is blurred by the system; whatever the phone says of it comes before this
        q = s.root / "system/product/etc/build.prop"
        if q.exists(): q.write_text(re.sub(r"(?m)^ro\.config\.(ringtone|notification_sound|alarm_alert)=.*\n", "", q.read_text()) + "\n# astraOS\nro.surface_flinger.supports_background_blur=1\nro.config.ringtone=Astra.ogg\nro.config.notification_sound=Astra.ogg\nro.config.alarm_alert=Alba.ogg\n" + ("" if s.arch != "x86_64" else
            # the pretended phone (720 x 1560) has its sensor for fingers beneath the glass, at the place where the S24 Ultra has it
            "persist.vendor.fingerprint.virtual.type=udfps\npersist.vendor.fingerprint.virtual.sensor_location=360:1163:73\n"))
        else: print("no build.prop of the product")
        # Android's index of apps would start a computer of its own inside the phone (a virtual machine for what is indexed), and another to
        # translate apps: nothing of ours needs either, and on the pretended phone they took a hundred times the time of every picture
        still = {"ro.appsearch.feature.enable_isolated_storage": "false", "ro.appsearch.feature.enable_aiseal": "0", "ro.enable.nonprotected_appsearch_vm": "false", "ro.config.isolated_compilation_enabled": "false"}
        for f in s.root.rglob("*.prop"):
            if f.is_file() and not f.is_symlink():
                a = f.read_text(errors="surrogateescape"); b = re.sub(r"(?m)^(" + "|".join(map(re.escape, still)) + r")=.*$", lambda m: f"{m[1]}={still[m[1]]}", a)
                if a != b: f.write_text(b, errors="surrogateescape"); print("no machine in the machine:", f.name)
        if q.exists(): q.write_text(q.read_text() + "".join(f"{k}={v}\n" for k, v in still.items() if k not in q.read_text()))
        # On a phone nobody gets root by asking for it: no su, no "adb root". (The pretended phone of try.sh needs it to look inside.)
        if s.arch == "arm64":
            for q in s.root.rglob("*.prop"):
                if not q.is_file() or q.is_symlink(): continue
                a = q.read_text(errors="surrogateescape"); b = re.sub(r"(?m)^ro\.debuggable=1$", "ro.debuggable=0", re.sub(r"(?m)^ro\.adb\.secure=0$", "ro.adb.secure=1", re.sub(r"(?m)^ro\.secure=0$", "ro.secure=1", a)))
                if a != b: q.write_text(b, errors="surrogateescape"); print("closed", q.relative_to(s.root))
            su = s.root / "system/xbin/su"
            if su.exists(): su.unlink(); print("without su")

    def pack(s):
        """An ext4 image that is only as large as what is in it."""
        used = int(run("du", "-sB1M", "--apparent-size", s.root).split()[0]); files = sum(1 for _ in s.root.rglob("*")); img = s.out / "system.img"; print(used, "MB in", files, "files")
        with open(img, "wb") as f: f.truncate((used + used // 10 + files // 200 + 120) << 20)
        run("mkfs.ext4", "-q", "-F", "-b", "4096", "-I", "256", "-m", "0", "-N", str(files + 2000), "-L", "/", "-O", "^has_journal,^metadata_csum,^64bit,^resize_inode,^orphan_file", img); m = s.w / "m"; m.mkdir(exist_ok=True); run("mount", "-o", "loop", img, m)
        run("rmdir", m / "lost+found"); run("cp", "-a", "--preserve=all", f"{s.root}/.", m); run("sync"); run("umount", m); subprocess.run(["e2fsck", "-fy", img], stdout=subprocess.DEVNULL); run("resize2fs", "-M", img); subprocess.run(["e2fsck", "-fy", img], stdout=subprocess.DEVNULL)
        h = hashlib.sha256()
        with open(img, "rb") as f:
            while b := f.read(1 << 22): h.update(b)
        n = s.info; j = {"name": "astraOS Mobile", "version": s.version, "arch": s.arch, "android": n["android"], "sdk": n["sdk"], "patch": n["patch"], "base": n["build"], "size": img.stat().st_size, "sha256": h.hexdigest(), "keys": "test"}
        (s.out / "rom.json").write_text(json.dumps(j, indent=2) + "\n"); print(j)

    def check(s):
        """What would keep it from starting."""
        r = s.root; bad = [p for p in ("system/bin/init", "system/system_ext/priv-app/SysBoard/SysBoard.apk", "system/framework/services.jar", "system/system_ext/priv-app/SystemUI") if not (r / p).exists()]
        none = [str(p.relative_to(r)) for p in (r / "system").rglob("*") if "security.selinux" not in os.listxattr(p, follow_symlinks=False)]
        if bad or none: sys.exit(f"missing: {bad}; without a label: {none[:8]} ({len(none)})")
        apps = sorted({p.name for d in ("app", "priv-app") for b in ("system", "system/system_ext", "system/product") for p in (r / b / d).glob("*")}); print(len(apps), "apps:", " ".join(apps))

def main():
    a = sys.argv[1:]; v = a[a.index("--version") + 1] if "--version" in a else re.search(r'version = "([0-9.]+)"', (H.parents[1] / "Cargo.toml").read_text())[1]
    r = Rom(a[0], P(a[1]).resolve(), P(a[2]).resolve(), P(a[3]).resolve(), v, P(a[a.index('--oem') + 1]).resolve() if '--oem' in a else None)
    for f in (r.parts, r.merge, r.ours, r.props, r.check, r.pack): print("==", f.__name__, flush=True); f()

if __name__ == "__main__": main()
