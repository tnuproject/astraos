#!/usr/bin/env python3
"""Writes assets/licences.json: everything in astraOS that others made,
with its licence and where its sources are. The packages of Debian come from the
list that image/debian/root.sh leaves beside the image.

    python3 tools/licences.py [packages.list]
    python3 tools/licences.py --ours       only the libraries anew; the rest stays as it is written there
"""
import json, os, re, subprocess, sys
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT + "/image")

# what a source says only in words, not in a form that programs read
WORDS = {"amd64-microcode": "AMD's licence for microcode (redistributable)", "fontconfig": "HPND and MIT", "libxcrypt": "LGPL-2.1-or-later", "orc": "BSD-3-Clause", "python3-defaults": "PSF-2.0", "unzip": "Info-ZIP", "zip": "Info-ZIP"}
X11 = r"(libx\w+|libice|libsm|libfontenc|libdrm|pixman|x11-xkb-utils|xkeyboard-config|xorg-server|xwayland)$"

def libraries(texts, seen):
    r = subprocess.run(["cargo", "metadata", "--format-version", "1", "--offline", "--locked"], capture_output=True, text=True, cwd=ROOT)
    if r.returncode: sys.exit("cargo metadata: " + r.stderr.strip()[-400:])
    ours = []
    for p in sorted(json.loads(r.stdout)["packages"], key=lambda p: p["name"]):
        if not p.get("source"): continue
        d = os.path.dirname(p["manifest_path"]); t = []
        for f in sorted(os.listdir(d)):
            if re.match(r"(?i)(licen[cs]e|copying|copyright|notice|unlicense)", f) and os.path.isfile(d + "/" + f):
                # Apache's text is the same everywhere: once is enough
                x = open(d + "/" + f, errors="replace").read().strip()
                if "Apache License" in x and "TERMS AND CONDITIONS" in x: x = re.sub(r"\n\s*APPENDIX: How to apply.*", "", x, flags=re.S); x = re.sub(r"[ \t]+", " ", x)
                k = re.sub(r"\s+", " ", x)
                if k not in seen: seen[k] = len(texts); texts.append(x)
                if seen[k] not in t: t.append(seen[k])
        ours.append([p["name"], p["version"], p.get("license") or "", p.get("repository") or "", t])
    return ours
def only_ours():
    to = ROOT + "/assets/licences.json"; d = json.load(open(to, encoding="utf-8")); texts = d["texts"]; n = len(d["ours"])
    d["ours"] = libraries(texts, {re.sub(r"\s+", " ", x): i for i, x in enumerate(texts)}); json.dump(d, open(to, "w"), ensure_ascii=False, separators=(",", ":")); print(f"{n} libraries before, {len(d['ours'])} now, {len(texts)} texts")
def main():
    p = sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, "build/image/packages.list")
    system = [["linux", "7.3", "GPL-2.0-only WITH Linux-syscall-note", "https://kernel.org", "https://sources.debian.org/src/linux/"]]
    for l in open(p):
        n, v, _, home, src, sv, lic = (l.rstrip("\n").split("\t") + [""] * 7)[:7]
        if n == "astraos": continue
        if n == "protontnu": system.append([n, v, lic or "BSD-3-Clause, LGPL-2.1-or-later and others", "https://github.com/tnuproject/protontnu", "https://github.com/tnuproject/protontnu"]); continue
        lic = lic or WORDS.get(src) or ("MIT" if re.match(X11, src) else "")
        system.append([n, v, lic, home, f"https://sources.debian.org/src/{src}/{sv.split(':')[-1]}/"])
    texts, seen = [], {}; ours = libraries(texts, seen)
    # the engine of WhatsAstra, as its build lists it (the repository lies beside this one)
    eng, names = [], [("GNU GENERAL PUBLIC LICENSE", "GPL-3.0"), ("Mozilla Public License", "MPL-2.0"), ("Apache License", "Apache-2.0"), ("Neither the name", "BSD-3-Clause"), ("Permission is hereby granted, free of charge", "MIT"), ("Permission to use, copy, modify, and distribute", "ISC"), ("Redistribution and use", "BSD-2-Clause")]
    f = os.environ.get("WHATSAPP_ENGINE") or os.path.join(ROOT, "../whatsastra/build/engine/engine-licences.txt")
    if os.path.exists(f):
        q = re.split(r"(?m)^===== (\S+)(?: (\S+))?\n", open(f).read())
        for n, v, x in zip(q[1::3], q[2::3], q[3::3]):
            x = x.strip(); k = re.sub(r"\s+", " ", x)
            if k not in seen: seen[k] = len(texts); texts.append(x)
            l = next((s for w, s in names if w in x), ""); own = n == "whatsastra-engine"
            eng.append([n, v or "", l + "-or-later" if own else l, "" if own else "https://go.dev" if n == "Go" else "https://pkg.go.dev/" + n, [seen[k]]])
    else: print("without the engine of WhatsAstra:", f, file=sys.stderr)
    fonts = [l.strip().split(" | ") for l in open(ROOT + "/assets/fonts/SOURCES.txt") if l.strip()]
    art = []
    for n, u, f in fonts:
        x = open(f"{ROOT}/assets/fonts/{f}").read().strip(); seen[f] = len(texts); texts.append(x); art.append([n, "", "OFL-1.1", u, [seen[f]]])
    art.append(["Phosphor Icons", "", "MIT", "https://github.com/phosphor-icons/core", []])
    # the voices that Miria fetches
    art += [["Piper", "2023.11.14-2", "MIT", "https://github.com/rhasspy/piper", []], ["Russian voice “denis” for Piper", "", "CC0-1.0", "https://huggingface.co/rhasspy/piper-voices/tree/main/ru/ru_RU/denis", []]]
    # what MyAstra for Android is built with
    art += [["AndroidX and Jetpack Compose", "", "Apache-2.0", "https://github.com/androidx/androidx", []], ["Kotlin", "", "Apache-2.0", "https://github.com/JetBrains/kotlin", []], ["OkHttp and Okio", "", "Apache-2.0", "https://github.com/square/okhttp", []]]
    for l in open(ROOT + "/assets/faces/SOURCES.txt"):
        q = l.strip().split(" — ")
        if len(q) >= 5: art.append([q[1], q[2], {"cc0": "CC0-1.0", "pdm": "Public Domain Mark"}.get(q[-2], q[-2]), q[-1], []])
    to = ROOT + "/assets/licences.json"
    json.dump({"system": system, "ours": ours, "whatsastra": eng, "art": art, "texts": texts}, open(to, "w"), ensure_ascii=False, separators=(",", ":"))
    print(f"{len(system)} packages, {len(ours)} libraries, {len(eng)} in WhatsAstra, {len(art)} fonts and pictures, {len(texts)} texts, {os.path.getsize(to)//1024} KB")
    print("without a licence in the index:", [a[0] for a in system if not a[2]])
only_ours() if sys.argv[1:] == ["--ours"] else main()
