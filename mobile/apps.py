#!/usr/bin/env python3
"""The apps of the system for phones: apps.py OUT KEY PLAYER [app...]; KEY "market": those that people get, from there

What lies in OUT is NAME.apkg, and NAME.apk, which is what Android takes out of it.

Each is the app of the computer from apps/, laid out for a phone by its own code, or (browser) the one in apps/NAME/phone.
PLAYER is the thin player of mobile/android/player: what the apps have in common lies in the system once. What people get is
signed with keys/astraos-apps.key, in the image and in the Market: an app with another key does not take the place of the one
that is there. They all have the version of the system that they belong to.
"""
import json, os, pathlib, re, shutil, subprocess, sys, tempfile, urllib.request

H = pathlib.Path(__file__).resolve().parents[1]
# what an app may use on a phone beyond what it says for computers, and what it opens there
APPS = {
    "browser": {}, "calculator": {}, "calendar": {"allow": ["days"]}, "calls": {}, "camera": {"opens": ["camera"]}, "chess": {}, "choose": {},
    "clock": {"allow": ["place"], "opens": ["alarm"]}, "contacts": {"allow": ["people", "calls"]}, "editor": {}, "files": {}, "mail": {}, "music": {}, "notes": {},
    "photos": {"opens": ["png", "jpg"]}, "preview": {"opens": ["pdf"]}, "reminders": {}, "stickies": {}, "videos": {}, "voice": {}, "weather": {"allow": ["place"]},
}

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

def main():
    if sys.argv[2] == "market":
        out = pathlib.Path(sys.argv[1]).resolve(); out.mkdir(parents=True, exist_ok=True); v = re.search(r'(?m)^version = "([0-9.]+)"', (H / "Cargo.toml").read_text())[1]
        return market(os.environ.get("APKG", H / "target/release/apkg"), out, sys.argv[4:] or list(APPS), re.sub(r"^(\d+\.\d+)\.0$", r"\1", v))
    out, key, player = (pathlib.Path(x).resolve() for x in sys.argv[1:4]); names = sys.argv[4:] or list(APPS); out.mkdir(parents=True, exist_ok=True)
    v = re.search(r'(?m)^version = "([0-9.]+)"', (H / "Cargo.toml").read_text())[1]; v = re.sub(r"^(\d+\.\d+)\.0$", r"\1", v); tool = os.environ.get("APKG", H / "target/release/apkg"); bad = []
    for n in names:
        with tempfile.TemporaryDirectory() as t:
            d = pathlib.Path(t) / n; a = H / "apps" / n; shutil.copytree(a, d, ignore=lambda p, l: ["phone"] if pathlib.Path(p) == a and (a / "phone/app.json").exists() else [])
            if (a / "phone/app.json").exists(): shutil.copytree(a / "phone", d, dirs_exist_ok=True)
            j = json.loads((d / "app.json").read_text()); more = APPS[n]; j["device"] = "phone"
            for k in ("run", "guest"): j.pop(k, None)
            j["allow"] = j.get("allow", []) + [x for x in more.get("allow", []) if x not in j.get("allow", [])]
            j["opens"] = more.get("opens", j.get("opens", [])); (d / "app.json").write_text(json.dumps(j, ensure_ascii=False, indent=2) + "\n")
            r = subprocess.run([tool, "pack", d, "-k", key, "-o", out / f"{n}.apkg", "--system", v], env={**os.environ, "ASTRA_PLAYER": str(player), "ASTRA_ASSETS": str(H / "assets")}, text=True, capture_output=True)
            if r.returncode: bad.append(n); print(n, "not packed:", (r.stderr or r.stdout).strip()[:600])
            else: inside(tool, out / f"{n}.apkg", out / f"{n}.apk"); print(n, v, (out / f"{n}.apkg").stat().st_size >> 10, "KB")
    sys.exit(f"{len(bad)} without a package" if bad else 0)

if __name__ == "__main__": main()
