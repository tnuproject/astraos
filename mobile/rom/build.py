#!/usr/bin/env python3
"""astraOS Mobile, one image for every phone. Needs root (it mounts, and keeps the labels of SELinux):

    build.py ARCH BASE APKS OUT [--version 27.1.2] [--oem FOLDER]

(--oem: drivers in the image itself, for trying them out in a pretended phone.) BASE is what get.sh fetched, APKS holds app.apk (SysBoard) look.apk (values for Android) and keys.apk (the dress of its keyboard). Into OUT go
system.img (all of the system in one ext4 image, as a generic system image has it: system_ext and product are folders in it)
and rom.json (what it is). No drivers are in it: those of the phone come from its own vendor partition and from the packs
of mobile/drivers, laid at /oem.
"""
import json, os, re, shutil, subprocess, sys, pathlib, hashlib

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
        s.drop("Launcher3QuickStep", "Launcher3", "Launcher3QuickStepGo", "QuickSearchBox", "ThreadNetworkDemoApp", "Provision", "SetupWizard")
        app, look, keys = (s.signed(s.apks / f"{n}.apk") for n in ("app", "look", "keys")); perms = s.manifest(app); print(len(perms), "permissions")
        s.put("/system/system_ext/priv-app/SysBoard/SysBoard.apk", app); s.put("/system/product/overlay/AstraLook/AstraLook.apk", look); s.put("/system/product/overlay/AstraKeys/AstraKeys.apk", keys)
        s.put("/system/system_ext/etc/permissions/privapp-permissions-astra.xml", '<?xml version="1.0" encoding="utf-8"?>\n<permissions>\n    <privapp-permissions package="it.astraos.sysboard">\n' + "".join(f'        <permission name="{p}"/>\n' for p in perms) + "    </privapp-permissions>\n</permissions>\n")
        ask = [p for p in perms if re.search(r"LOCATION|NEARBY|BLUETOOTH_CONNECT|READ_PHONE_STATE|READ_CALENDAR|READ_MEDIA|POST_NOTIF", p)]
        s.put("/system/system_ext/etc/default-permissions/default-permissions-astra.xml", '<?xml version="1.0" encoding="utf-8"?>\n<exceptions>\n    <exception package="it.astraos.sysboard">\n' + "".join(f'        <permission name="{p}" fixed="true"/>\n' for p in ask) + '    </exception>\n    <exception package="com.android.inputmethod.latin">\n        <permission name="android.permission.READ_CONTACTS" fixed="false"/>\n    </exception>\n</exceptions>\n')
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

    def props(s):
        p = s.root / "system/build.prop"; t = p.read_text(); v = s.version; n = s.info
        set_ = {"ro.build.display.id": f"astraOS {v} ({n['build']})"}
        for k, x in set_.items(): t = re.sub(rf"(?m)^{re.escape(k)}=.*$", f"{k}={x}", t)
        t += f"\n# astraOS\nro.astraos.version={v}\nro.astraos.base={n['build']}\nro.astraos.kind=mobile\nro.config.wallpaper=/product/media/astra/wallpaper.png\n# (what a pack of drivers says about its phone)\nimport /oem/oem.prop ro.astraos.*\n"
        p.write_text(t)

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
