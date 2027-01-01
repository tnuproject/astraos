#!/usr/bin/env python3
"""The apps of the system for phones: apps.py OUT KEY PLAYER [app...]; KEY "market": those that people get, from there

What lies in OUT is NAME.apkg, and NAME.apk, which is what Android takes out of it.

Each is the app of the computer from apps/, laid out for a phone by its own code, or (browser) the one in apps/NAME/phone.
Those that only a phone has (maps, books, podcasts, translate, compass, cards, steps, lens, tips) are in mobile/apps.
PLAYER is the thin player of mobile/android/player: what the apps have in common lies in the system once. What people get is
signed with keys/astraos-apps.key, in the image and in the Market: an app with another key does not take the place of the one
that is there. They all have the version of the system that they belong to.

Instead of an app of the system, a folder: a client (its app/ with phone/ in it), with its own version and signed with KEY too.
One that shows a site has only phone/src/site.lyra; the rest is in mobile/clients/site.

MeChat is an app of Android already (phone/mechat): mechat=SIGNED.apk packs what tools/phone.py has signed.
"""
import json, os, pathlib, re, shutil, subprocess, sys, tempfile, urllib.request, zipfile

H = pathlib.Path(__file__).resolve().parents[1]
# what an app may use on a phone beyond what it says for computers, and what it opens there
APPS = {
    "steps": {}, "lens": {}, "books": {"opens": ["epub"]}, "browser": {}, "calculator": {}, "calendar": {"allow": ["days"]}, "calls": {}, "camera": {"opens": ["camera"]}, "chess": {}, "choose": {}, "compass": {}, "cards": {}, "tips": {},
    "clock": {"allow": ["place"], "opens": ["alarm"]}, "contacts": {"allow": ["people", "calls"]}, "editor": {}, "files": {}, "mail": {}, "maps": {"opens": ["geo"]}, "music": {}, "notes": {},
    "photos": {"opens": ["png", "jpg"]}, "podcasts": {}, "preview": {"opens": ["pdf"]}, "reminders": {}, "stickies": {}, "translate": {}, "videos": {}, "voice": {}, "weather": {"allow": ["place"]},
}

# those that are in the phone from the start: the ones that have a picture of our own hand. ("choose" and "preview" show nobody an icon: they are what
# the system opens files with.) All others are in the Market
COMES = "browser calculator calendar calls camera choose clock contacts files mail music notes photos preview videos weather".split()

MAKER = "f40ea582fa05aa8e83b4cd3452c93fe587ca7d9ddae383a77d70598b6c9ded53"

def inside(tool, f, out):
    with tempfile.TemporaryDirectory() as t: subprocess.run([tool, "unpack", f, t], check=True, stdout=subprocess.DEVNULL); shutil.copyfile(pathlib.Path(t) / "app.apk", out)

def market(tool, out, names, v):
    """Those in the Market have the signature of astraOS, and nobody else's is taken."""
    for n in names:
        f = out / f"{n}.apkg"; r = urllib.request.Request(f"https://astraos.it/api/market/file/{n}/{v}?on=phone", headers={"User-Agent": "Mozilla/5.0 (compatible; build-script)"})
        with urllib.request.urlopen(r, timeout=120) as a: f.write_bytes(a.read())
        i = subprocess.run([tool, "info", f], check=True, text=True, capture_output=True).stdout
        if MAKER not in i: sys.exit(f"{n}: not signed by astraOS\n{i[-300:]}")
        inside(tool, f, out / f"{n}.apk"); print(n, v, "from the Market")

def lean(player, abi, to):
    """The player for one kind of processor only: what goes to the Market is for phones, not for the computer that tries it."""
    with zipfile.ZipFile(player) as a, zipfile.ZipFile(to, "w") as b:
        for i in a.infolist():
            if not i.filename.startswith("lib/") or i.filename.startswith(f"lib/{abi}/"): b.writestr(i, a.read(i), i.compress_type)
    return to

def ready(tool, out, key, n, f):
    """An app that is one of Android already, with its own signature and version."""
    with tempfile.TemporaryDirectory() as t:
        d = pathlib.Path(t); j = json.loads((H / "apps" / n / "app.json").read_text()); j.update(device="phone", version=(H / "phone" / n / "version.txt").read_text().strip(), system="27.1"); [j.pop(k, None) for k in ("run", "guest", "allow", "opens")]
        (d / "app.json").write_text(json.dumps(j, ensure_ascii=False, indent=2) + "\n"); shutil.copyfile(f, d / "app.apk"); subprocess.run([tool, "pack", d, "-k", key, "-o", out / f"{n}.apkg"], env={**os.environ, "ASTRA_ASSETS": str(H / "assets")}, check=True, stdout=subprocess.DEVNULL); print(n, j["version"], (out / f"{n}.apkg").stat().st_size >> 10, "KB")

def main():
    if sys.argv[2] == "market":
        out = pathlib.Path(sys.argv[1]).resolve(); out.mkdir(parents=True, exist_ok=True); v = re.search(r'(?m)^version = "([0-9.]+)"', (H / "Cargo.toml").read_text())[1]
        tool = os.environ.get("APKG", H / "target/release/apkg"); hid = [n for n in APPS if any((x / n / "app.json").exists() and json.loads((x / n / "app.json").read_text()).get("hidden") for x in (H / "apps", H / "mobile/apps"))]
        market(tool, out, sys.argv[4:] or [n for n in COMES if n not in hid], re.sub(r"^(\d+\.\d+)\.0$", r"\1", v))
        # (what nobody sees as an app is not in the Market: it comes new with the system only, with a key that is thrown away)
        if not sys.argv[4:] and hid:
            with tempfile.TemporaryDirectory() as t: subprocess.run([sys.executable, __file__, str(out), f"{t}/key", sys.argv[3], *(n for n in hid if n in COMES)], check=True)
        return None if sys.argv[4:] else market(tool, out, ["mechat"], (H / "phone/mechat/version.txt").read_text().strip())
    out, key, player = (pathlib.Path(x).resolve() for x in sys.argv[1:4]); names = [x for n in sys.argv[4:] or ["come"] for x in ({"come": COMES, "more": [x for x in APPS if x not in COMES]}.get(n) or [n])]; out.mkdir(parents=True, exist_ok=True)
    v = re.search(r'(?m)^version = "([0-9.]+)"', (H / "Cargo.toml").read_text())[1]; v = re.sub(r"^(\d+\.\d+)\.0$", r"\1", v); tool = os.environ.get("APKG", H / "target/release/apkg"); bad = []
    for n in names:
        if "=" in n: ready(tool, out, key, *n.split("=", 1)); continue
        with tempfile.TemporaryDirectory() as t:
            own = "/" in n; a = pathlib.Path(n).resolve() if own else next(x for x in (H / "apps" / n, H / "mobile/apps" / n) if x.is_dir()); n = json.loads((a / "app.json").read_text())["id"] if own else n; d = pathlib.Path(t) / n; shutil.copytree(a, d, ignore=lambda p, l: ["phone", "bin", "pics", "api.json"] if pathlib.Path(p) == a and (own or (a / "phone/app.json").exists()) else [])
            # (programs beside it, and keys of a service that belong to them, stay on the computer)
            # (the phone's half of a client lies with it, or here: mobile/clients/NAME; its words come to those that are there)
            ph = a / "phone" if not own or (a / "phone").is_dir() else H / "mobile/clients" / a.parent.name
            # (the small ones of the Market, store/, are the same on both: only from which system on is another thing)
            both = a.parent.name == "store"
            if own and not both or (ph / "app.json").exists():
                shutil.copytree(ph, d, dirs_exist_ok=True, ignore=shutil.ignore_patterns("lang") if own else None)
                # (an app with a program of its own for phones, phone/bin/android-*: the key of its service, which lies beside it and in no
                # repository, goes along; only for the processors that are wanted)
                if own and (d / "bin").is_dir():
                    if (a / "api.json").exists(): shutil.copy(a / "api.json", d / "bin/api.json")
                    if (only := os.environ.get("ASTRA_ABI")): [shutil.rmtree(x) for x in (d / "bin").glob("android-*") if x.name != {"arm64-v8a": "android-aarch64"}.get(only, "android-" + only)]
                for w in [*ph.glob("lang/*.txt"), *(H / "mobile/clients/site/lang").glob("*.txt")] if own and ph != a / "phone" else []:
                    (d / "lang").mkdir(exist_ok=True); f = d / "lang" / w.name; old = f.read_text().rstrip("\n") + "\n" if f.exists() else ""; had = {x.split(" = ")[0] for x in old.split("\n")}
                    f.write_text(old + "".join(x + "\n" for x in w.read_text().split("\n") if " = " in x and x.split(" = ")[0] not in had))
            # (a client that shows a site has only what is its own; how it is shown is the same for all)
            if own and not both and (ph / "src/site.lyra").exists() and not (ph / "src/main.lyra").exists(): shutil.rmtree(d / "src"); shutil.copytree(H / "mobile/clients/site/src", d / "src"); shutil.copy(ph / "src/site.lyra", d / "src")
            # (phone/app.json of a client says only what is different there: "about" for one)
            j = json.loads((a / "app.json").read_text()) if own else {}; j.update(json.loads((d / "app.json").read_text())); more = APPS.get(n, {}); j["device"] = "phone"
            if both: j["system"] = "27.1"
            for k in ("run", "guest"): j.pop(k, None)
            # (with libVLC: the player that has it, beside the other)
            by = player.with_name(f"player-{j.pop('player')}.apk") if "player" in j else player
            films = "vlc" in by.name
            # (a player without the engine in it says that it wants the one of the system; one that says nothing closes at the start)
            with zipfile.ZipFile(by) as z:
                if not any(i.endswith("/libplayer.so") for i in z.namelist()) and "libplayer.astra.so".encode("utf-16-le") not in (m := z.read("AndroidManifest.xml")) and b"libplayer.astra.so" not in m: sys.exit(f"{by.name}: no engine, and its manifest does not name that of the system")
            if (only := os.environ.get("ASTRA_ABI")): by = lean(by, only, pathlib.Path(t) / "player.apk")
            j["allow"] = [x for x in j.get("allow", []) if x != "programs"] + [x for x in more.get("allow", []) if x not in j.get("allow", [])]
            # (what somebody sends or keeps is chosen in the page of the system: only what goes through all videos itself needs all files)
            if own and not films: j["allow"] = [x for x in j["allow"] if x != "files"]
            j["opens"] = more.get("opens", j.get("opens", [])); (d / "app.json").write_text(json.dumps(j, ensure_ascii=False, indent=2) + "\n")
            r = subprocess.run([tool, "pack", d, "-k", key, "-o", out / f"{n}.apkg", *([] if own else ["--system", v])], env={**os.environ, "ASTRA_PLAYER": str(by), "ASTRA_ASSETS": str(H / "assets")}, text=True, capture_output=True)
            if r.returncode: bad.append(n); print(n, "not packed:", (r.stderr or r.stdout).strip()[:600])
            else: inside(tool, out / f"{n}.apkg", out / f"{n}.apk"); print(n, j["version"] if own else v, (out / f"{n}.apkg").stat().st_size >> 10, "KB")
    sys.exit(f"{len(bad)} without a package" if bad else 0)

if __name__ == "__main__": main()
