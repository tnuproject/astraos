#!/usr/bin/env python3
"""The words of the system and of its apps, for those who translate them.

    python3 tools/words.py              how much is done in every language
    python3 tools/words.py it           what is missing in Italian ("English = " lines)
    python3 tools/words.py it more.txt  puts these lines in and sorts the file
    python3 tools/words.py loose        strings of apps that look like words but are not looked up

assets/lang/CODE.txt has "English = translation" on every line; {} stands for
something that is put in, a line break is written \\n. What comes from tables
and cannot be found in the code is in tools/words.txt.
"""
import glob, json, os, re, subprocess, sys
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); # marks of file formats and words that are looked for in letters: the same everywhere
SAME = {"Site", "The phone's half of apps that show an official site. Their own app/phone/src/site.lyra takes the place of the one here.", "HDR", "EGL does not start", "toggle-maximize", "none", "menu", "Astra", "astra", "Inter 10", "JetBrains Mono 10", "grayscale", "rgb", "Astra-dark", "QUOTED-PRINTABLE", "WORK", "CELL", "MOBILE", "END:VCARD", "Path=", "in allegato", "ti allego", "vi allego", "pièce jointe", "im anhang", "em anexo", '<incomingServer type="imap"', "LicenseRef-proprietary", "Name=", "h:mm a", "XXXX XXXX XXXX XXXX …", "SHELL", "ASTRA Bubble Motion", "MM-dd"}
LANGS = ["it", "es", "fr", "de", "pt", "ru", "uk", "ja", "ko", "zh"]
APKG = next((p for p in (ROOT + "/target/release/apkg", ROOT + "/target/debug/apkg") if os.path.exists(p)), None) or sys.exit("first: cargo build -p lyra")
def lyra(*a): return subprocess.run([APKG, "words", *a], check=True, capture_output=True, text=True, stdin=subprocess.DEVNULL).stdout.split("\n")
def plain(s): return s.replace('\\"', '"').replace("\\u{2019}", "’").replace("\\u{201c}", "“").replace("\\u{201d}", "”").replace("\\u{2026}", "…")
def letters(s): return re.search(r"[^\W\d_]{2}", s.replace("{}", "").replace("\\n", " "))
SMALL = set(open(os.path.dirname(os.path.abspath(__file__)) + "/words-small.txt").read().split())
def machine(s):
    """names of symbols, keys, files and dates: nothing that people read"""
    if re.fullmatch(r"[a-zEHM' ,.:\-]*(EEEE?|MMMM?|HH|yyyy)[a-zA-Z' ,.:\-]*", s): return True
    if " " in s: return False
    return s not in SMALL and (s[0].islower() or not s[0].isalpha() or re.search(r"[/_+]|\w\.\w", s) is not None or s in ("END:VEVENT", "END:VCALENDAR", "NAME", "AC"))
def sources():
    """word -> where it is"""
    o = {}
    def put(s, w):
        s = s.strip()
        if s not in SAME and letters(s) and not machine(s): o.setdefault(s, w)
    for a in sorted(glob.glob(ROOT + "/apps/*") + glob.glob(ROOT + "/apps/*/phone") + [ROOT + "/mobile/clients/site"]):
        for s in lyra(a): put(s, os.path.basename(a))
        if os.path.exists(a + "/app.json"): o.setdefault(json.load(open(a + "/app.json")).get("about", ""), os.path.basename(a))
    for p in sorted(glob.glob(ROOT + "/sysboard/src/**/*.rs", recursive=True) + glob.glob(ROOT + "/crates/*/src/**/*.rs", recursive=True) + glob.glob(ROOT + "/astrad/src/*.rs") + glob.glob(ROOT + "/mobile/sysboard/src/*.rs")):
        x = re.split(r"#\[cfg\(test\)\]\s*mod ", open(p).read())[0]; w = os.path.relpath(p, ROOT)  # (a single thing for tests may stand above more words)
        for s in re.findall(r'\btf?\(\s*"((?:[^"\\]|\\.)*)"', x):
            s = plain(s).strip()  # what is looked up by hand is a word, however small
            if letters(s) and s not in SAME: o.setdefault(s, w)
        for m in re.finditer(r"\bt\(\s*(?:if|match)\b", x):  # t(if … { "A" } else { "B" })
            i = j = m.end(); d = 1
            while j < len(x) and d:
                if x[j] == '"':
                    j += 1
                    while x[j] != '"': j += 2 if x[j] == "\\" else 1
                d += {"(": 1, ")": -1}.get(x[j], 0); j += 1
            for s in re.findall(r'"((?:[^"\\]|\\.)*)"', re.sub(r'(==|=>|has\(|contains\()\s*"[^"]*"(?=\s*(\{|&&|\|\|))', "", x[i:j])): put(plain(s), w)
        if "/release/" in p or "/apkg/" in p: continue
        for s in re.findall(r'\bErr\(\s*"([A-Z](?:[^"\\]|\\.)*)"', x): put(plain(s), w)
        for s in re.findall(r'(?:\bgone\(|"wrong"\] = )"([A-Z](?:[^"\\]|\\.)*)"', x): put(plain(s), w)  # (why a program cannot be added)
        for s in re.findall(r'(?:ok_or|ok_or_else|map_err)\(\s*(?:\|_\|\s*|\|\|\s*)?"((?:[^"\\]|\\.)* (?:[^"\\]|\\.)*)"', x):
            if re.match(r"[A-Z]|astraID", s) and w.startswith(("crates/link", "crates/post", "sysboard", "crates/home", "crates/lyra", "astrad")): o.setdefault(plain(s), w)
    for p in json.load(open(ROOT + "/assets/linux/packs.json")):
        if not p.get("hidden"): [o.setdefault(p[k], "packs") for k in ("name", "about", "long") if p.get(k)]
    for l in open(ROOT + "/tools/words.txt"): o.setdefault(l.strip(), "table")
    o.pop("", None); return o
def read(l):
    p = f"{ROOT}/assets/lang/{l}.txt"; return dict(x.rstrip("\n").split(" = ", 1) for x in open(p) if " = " in x) if os.path.exists(p) else {}
def write(l, d): os.makedirs(ROOT + "/assets/lang", exist_ok=True); open(f"{ROOT}/assets/lang/{l}.txt", "w").write("".join(f"{a} = {b}\n" for a, b in sorted(d.items(), key=lambda x: (x[0].lower(), x[0]))))
def main():
    a = sys.argv[1:]
    if a and a[0] == "loose":
        for p in sorted(glob.glob(ROOT + "/apps/*") + glob.glob(ROOT + "/apps/*/phone") + [ROOT + "/mobile/clients/site"]):
            l = lyra(p, "--all"); k = l.index("----"); on = set(l[:k]); v = [s for s in l[k + 1:] if s not in on and re.match(r"[A-Z][a-z]", s)]
            if v: print(f"## {os.path.basename(p)}: " + " | ".join(v))
        return
    src = sources()
    if not a:
        for l in LANGS: d = read(l); print(f"{l}: {sum(s in d for s in src)} of {len(src)}, {sum(s not in src for s in d)} of no use")
        sys.exit(any(s not in read(l) for l in LANGS for s in src))
    d = read(a[0])
    if len(a) > 1:
        bad = 0
        for x in open(a[1]):
            x = x.rstrip("\n")
            if " = " not in x: continue
            k, v = x.split(" = ", 1); k = k.strip(); v = v.strip()
            if k not in src: print("not in the code:", k); bad += 1; continue
            if k.count("{}") != v.count("{}") or k.count("\\n") != v.count("\\n"): print("not the same shape:", x); bad += 1; continue
            d[k] = v
        write(a[0], {k: v for k, v in d.items() if k in src}); print(f"{sum(s in d for s in src)} of {len(src)}" + (f", {bad} refused" if bad else "")); return
    for s, w in src.items():
        if s not in d: print(s)
if __name__ == "__main__": main()
