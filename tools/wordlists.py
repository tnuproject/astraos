#!/usr/bin/env python3
"""Words for the keyboard of phones: assets/words/LANG.z, from the lists of the keyboard of Android (LatinIME, Apache License 2.0).

    wordlists.py [LANG...]

In a file (zlib) there is one word on each line and, after a tab, how often it is used (0 to 255, a step is a factor of 1.15), sorted by
the word. Rare words are left out: they cost memory, and a typo is more often a common word than one of them. Words that may offend
are known (they are not corrected) but never offered: they have the frequency 1.

Chinese and Japanese are written with the sound of a word: there a line is the sound (pinyin without spaces, hiragana), the word and
what it costs (500 for each factor of e that it is rarer). They come from the keyboard for pinyin of Android (Apache License 2.0) and
from the open dictionary of Mozc (IPAdic, Okinawa dictionary: see assets/legal/words-ja.txt)."""
import base64, gzip, math, pathlib, re, sys, urllib.request, zlib
AT = "https://android.googlesource.com/platform/packages/inputmethods/LatinIME/+/refs/heads/main/dictionaries/{}_wordlist.combined.gz?format=TEXT"
OUT = pathlib.Path(__file__).resolve().parents[1] / "assets/words"
MOST = 110_000

def get(l, near=None):
    f = pathlib.Path(near) / f"{l}.b64" if near else None
    b = f.read_bytes() if f and f.is_file() else urllib.request.urlopen(urllib.request.Request(AT.format(l), headers={"User-Agent": "wordlists"}), timeout=120).read()
    return gzip.decompress(base64.b64decode(b)).decode()

def words(t):
    had = {}
    for l in t.splitlines():
        m = re.match(r" word=([^,]+),f=(\d+),(.*)", l)
        if not m or "not_a_word=true" in m[3]: continue
        w, f = m[1].replace("’", "'"), int(m[2])
        if len(w) > 24 or not re.fullmatch(r"[^\W\d_]+(['\-][^\W\d_]+)*'?", w): continue
        if "possibly_offensive=true" in m[3]: f = 1
        elif f < 2: continue
        had[w] = max(f, had.get(w, 0))
    return had

PINYIN = "https://android.googlesource.com/platform/packages/inputmethods/PinyinIME/+/refs/heads/main/jni/data/rawdict_utf16_65105_freq.txt?format=TEXT"
MOZC = "https://raw.githubusercontent.com/google/mozc/master/src/data/dictionary_oss/dictionary0{}.txt"
def fetch(u, near): return near.read_bytes() if near and near.is_file() else urllib.request.urlopen(urllib.request.Request(u, headers={"User-Agent": "wordlists"}), timeout=300).read()
def sounds(l, near):
    near = near and pathlib.Path(near); had = {}
    if l == "zh":
        v = []
        for x in base64.b64decode(fetch(PINYIN, near and near / "py.b64")).decode("utf-16").splitlines():
            p = x.split()
            if len(p) > 3: v.append(("".join(p[3:]).replace("ü", "v"), p[0], float(p[1]) * (0.05 if p[2] == "1" else 1)))
        all_ = sum(x[2] for x in v)
        for a, w, f in v: had[a, w] = min(had.get((a, w), 99999), int(-500 * math.log(max(f, 0.01) / all_)))
        most = 70_000
    else:
        for i in range(10):
            for x in fetch(MOZC.format(i), near and near / "moz" / f"{i}.txt").decode().splitlines():
                a, _, _, k, w = x.split("\t")[:5]
                if len(a) <= 12 and len(w) <= 12: had[a, w] = min(had.get((a, w), 99999), int(k))
        most = 130_000
    v = sorted(had.items(), key=lambda x: x[1])[:most]; b = "".join(f"{a}\t{w}\t{k}\n" for (a, w), k in sorted(v, key=lambda x: (x[0][0], x[1]))).encode(); z = zlib.compress(b, 9); (OUT / f"{l}.z").write_bytes(z); print(l, len(had), len(v), len(b), len(z))

if __name__ == "__main__":
    a = sys.argv[1:]; near = a.pop(0)[1:] if a and a[0].startswith("@") else None; OUT.mkdir(exist_ok=True)
    for l in a or ["it", "en", "de", "es", "fr", "pt", "ru", "zh", "ja"]:
        if l in ("zh", "ja"): sounds(l, near); continue
        had = words(get({"pt": "pt_BR"}.get(l, l), near))
        if l == "pt": # as it is written in Portugal, too
            for w, f in words(get("pt_PT", near)).items(): had[w] = max(f, had.get(w, 0))
        l_ = sorted(had.items(), key=lambda x: (x[1] != 1, -x[1]))[:MOST]; b = "".join(f"{w}\t{f}\n" for w, f in sorted(l_)).encode()
        z = zlib.compress(b, 9); (OUT / f"{l}.z").write_bytes(z); print(l, len(had), len(l_), min(f for _, f in l_ if f != 1), len(b), len(z))
