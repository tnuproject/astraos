#!/usr/bin/env python3
"""licences.py: what a phone with astraOS is made of, for Settings > General > About > Licences. The crates, the letters and the
pictures are taken from the list of the computer (assets/licences.json, tools/licences.py); what only the phone has is written here.
The file is assets/phone-licences.json: {"phone": [[name, version, licence, address, [texts]]...], "ours": ..., "art": ..., "texts": [...]}"""
import json, pathlib
H = pathlib.Path(__file__).resolve().parent.parent
# name, licence, address
PHONE = [["Android Open Source Project", "Apache-2.0", "https://source.android.com"], ["Linux", "GPL-2.0", "https://kernel.org"], ["Chromium (WebView)", "BSD-3-Clause", "https://www.chromium.org"],
    ["AndroidX, Jetpack Compose, Media3", "Apache-2.0", "https://developer.android.com/jetpack/androidx"], ["Kotlin, kotlinx.coroutines", "Apache-2.0", "https://kotlinlang.org"], ["OkHttp", "Apache-2.0", "https://square.github.io/okhttp"],
    ["gplayapi", "GPL-3.0-or-later", "https://gitlab.com/AuroraOSS/gplayapi"], ["llama.cpp", "MIT", "https://github.com/ggml-org/llama.cpp"], ["whisper.cpp", "MIT", "https://github.com/ggml-org/whisper.cpp"]]
MIT = """Copyright (c) 2023-2026 The ggml authors

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE."""
BSD = """Copyright 2015 The Chromium Authors

Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are met:

* Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.

* Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution.

* Neither the name of Google LLC nor the names of its contributors may be used to endorse or promote products derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE."""

def main():
    j = json.loads((H / "assets/licences.json").read_text()); texts, place = [], {}
    def text(s):
        # (lines that were broken for a narrow screen flow again; a paragraph stays one)
        s = "\n\n".join(p if any(l.startswith("    ") for l in p.split("\n")) else " ".join(l.strip() for l in p.split("\n") if l.strip()) for p in s.replace("\r", "").split("\n\n") if p.strip())
        return place.setdefault(s, len(place)) if s in place else (place.setdefault(s, len(texts)), texts.append(s))[0]
    def rows(l): return [[n, v, lic, at, [text(j["texts"][i]) for i in t]] for n, v, lic, at, t in l]
    old = j["texts"]; apache = next(t for t in old if t.startswith("Apache License") and "END OF TERMS" in t)
    gpl2 = (H / "assets/legal/gpl-2.txt").read_text(); gpl3 = (H / "LICENSE").read_text()
    of = {"Apache-2.0": apache, "GPL-2.0": gpl2, "GPL-3.0-or-later": gpl3, "MIT": MIT, "BSD-3-Clause": BSD}
    phone = [["astraOS", (H / "Cargo.toml").read_text().split('version = "')[1].split('"')[0], "GPL-3.0-or-later", "https://github.com/tnuproject/astraos", [text(gpl3)]]] + [[n, "", lic, at, [text(of[lic])]] for n, lic, at in PHONE]
    o = {"phone": phone, "ours": rows(j["ours"]), "art": rows(j["art"]), "texts": texts}
    f = H / "assets/phone-licences.json"; f.write_text(json.dumps(o, ensure_ascii=False, separators=(",", ":"))); print(f"{len(phone)} + {len(o['ours'])} + {len(o['art'])}, {len(texts)} texts, {f.stat().st_size >> 10} KB")

if __name__ == "__main__": main()
