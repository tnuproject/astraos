#!/usr/bin/env python3
"""Takes from the rest of astraOS what MeChat for Android shows too: the
letters, the symbols it uses, the words, the pieces of chess, and the licences
of what it is made of. Runs before every build."""
import json, os, re, shutil, subprocess, sys
HERE = os.path.dirname(os.path.abspath(__file__)); ROOT = os.path.dirname(os.path.dirname(HERE)); MAIN = HERE + "/src/main"; sys.path.insert(0, HERE); import words
font, put = MAIN + "/res/font", MAIN + "/assets"
for d in (font, put): shutil.rmtree(d, ignore_errors=True); os.makedirs(d)
shutil.copyfile(f"{ROOT}/assets/fonts/Inter.ttf", f"{font}/inter.ttf"); shutil.copyfile(f"{ROOT}/apps/mechat/pieces.json", f"{put}/pieces.json")
used = set(re.findall(r'"([a-z][a-z0-9-]*(?:\.fill|\.bold)?)"', words.code)); had = set()
with open(put + "/symbols.txt", "w") as o:
    for l in open(ROOT + "/assets/symbols.txt"):
        n, w, p = l.rstrip("\n").split("\t"); full = n + {"r": "", "f": ".fill", "b": ".bold"}[w]
        if full in used: o.write(f"{full}\t{p}\n"); had.add(full)
# (act("chat.seen", …) is a question to one of the engines, not a button)
for m in set(re.findall(r'(?<![.\w])(?:Sym|Round|Pick|Line|Tile|Nothing|act|big)\((?:if \([^)]*\) )?"([a-z0-9.-]+)"', words.code)) - had - {"chat.seen"}: raise SystemExit(f"there is no symbol {m}")
os.makedirs(put + "/lang")
for l in words.L: open(f"{put}/lang/{l}.txt", "w").write("".join(f"{k} = {v}\n" for k, v in words.words(l).items()))
# ---- the licences: ours, the letters, the symbols, what Android itself brings, and every crate of the engine
def text(p): return open(p, errors="replace").read().strip()
out = ["MeChat\nGPL-3.0-or-later. The source is at https://github.com/tnuproject/astraos (phone/mechat, phone/engine).", "Inter\nCopyright The Inter Project Authors (https://github.com/rsms/inter). SIL Open Font License 1.1.", "Phosphor Icons\n" + text(ROOT + "/assets/symbols-LICENSE"), "AndroidX, Jetpack Compose, Kotlin, kotlinx.coroutines\nCopyright The Android Open Source Project, JetBrains s.r.o. and contributors. Apache License 2.0: https://www.apache.org/licenses/LICENSE-2.0"]
try: meta = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", "aarch64-linux-android"], cwd=ROOT + "/phone/engine", capture_output=True, check=True).stdout)
except (OSError, subprocess.CalledProcessError) as e:
    if os.environ.get("CI"): sys.exit(f"the licences of the engine cannot be read: {getattr(e, 'stderr', e)}")  # what is given to others has them
    print("without the licences of the engine:", getattr(e, "stderr", e)); meta = {"packages": []}
seen = {}
for p in sorted(meta["packages"], key=lambda p: p["name"]):
    if not p["source"]: continue
    d = os.path.dirname(p["manifest_path"]); f = [x for x in sorted(os.listdir(d)) if re.match(r"(licen[cs]e|copying|notice|copyright|unlicense)", x, re.I) and os.path.isfile(d + "/" + x)]; mit = [x for x in f if "mit" in x.lower()]
    t = "\n\n".join(text(f"{d}/{x}") for x in (mit[:1] or f)); seen.setdefault(re.sub(r"\n{3,}", "\n\n", t) or "(" + (p["license"] or "?") + ")", []).append(f"{p['name']} {p['version']} ({p['license']})")
out += [", ".join(n) + "\n" + t for t, n in seen.items()]
open(put + "/licences.txt", "w").write("\n\n\n".join(re.sub(r"\n{3,}", "\n\n", x) for x in out))
print(f"{len(had)} symbols, {len(words.L)} languages, {len(meta['packages'])} crates")
