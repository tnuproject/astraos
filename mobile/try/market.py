#!/usr/bin/env python3
"""A Market for the pretended phone (walk.sh): market.py ORBITA.apkg PORT. It has one app of astraOS, and what is in the same
package once more as a plain app for Android. Not the server: only what the pages ask for."""
import hashlib, http.server, json, os, struct, sys, urllib.parse
HERE = os.path.dirname(os.path.abspath(__file__)); f = open(sys.argv[1], "rb").read(); port = int(sys.argv[2])
assert f[:6] == b"APKGP\n"; n = struct.unpack("<I", f[6:10])[0]; head = json.loads(f[10:10 + n]); m = head.get("manifest", head); key = f[-96:-64].hex()
e = next(x for x in head["files"] if x["name"] == "app.apk"); apk = f[10 + n + e["at"]:][:e["len"]]
sha = lambda b: hashlib.sha256(b).hexdigest(); icon = lambda k: "/pic/%s.png" % k; base = "http://localhost:%d" % port
ours = {"id": m["id"], "name": m["name"], "author": "astraOS", "about": m.get("about", ""), "icon": icon("weather"), "version": m["version"], "size": len(f), "sum": sha(f), "key": key, "file": "/orbita.apkg", "long": "Stars, planets and what you saw of them, night after night.", "shots": ["/pic/weather.png"], "allow": ["network", "camera", "notes"]}
# (the plain one has another name on its icon, but it is the same package: so one is taken away before the other is fetched)
droid = {"id": "it.astraos.orbita", "name": "Orbita for Android", "by": "Anna", "about": "The same, as an app for Android.", "icon": icon("clock"), "version": "1.0", "code": 1, "size": len(apk), "sum": sha(apk), "file": base + "/orbita.apk", "licence": "GPL-3.0-or-later", "may": ["INTERNET", "CAMERA"], "but": ["NonFreeNet"], "long": "<p>Looks <b>up</b>.</p>"}
bad = dict(droid, id="org.example.other", name="Not what it says", icon=icon("notes"))
less = lambda o: {k: v for k, v in o.items() if k in ("id", "name", "by", "author", "about", "icon", "version", "code", "size")}
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        p = urllib.parse.urlparse(self.path).path; b = None; kind = "application/json"
        if p == "/orbita.apkg": b, kind = f, "application/octet-stream"
        elif p == "/orbita.apk": b, kind = apk, "application/octet-stream"
        elif p.startswith("/pic/"): b, kind = open(os.path.join(HERE, "../../assets/icons/png", os.path.basename(p)), "rb").read(), "image/png"
        else: v = {"/api/market/home": {"first": [less(ours)], "new": [], "top": [less(ours)], "ours": []}, "/api/droid/home": {"first": [less(droid), less(bad)], "new": [less(droid)], "fresh": []}, "/api/market/app/" + ours["id"]: ours, "/api/droid/app/" + droid["id"]: droid, "/api/droid/app/" + bad["id"]: bad, "/api/market/updates": [], "/api/droid/updates": []}.get(p); b = None if v is None else json.dumps(v).encode()
        self.send_response(404 if b is None else 200); self.send_header("Content-Type", kind); self.send_header("Content-Length", str(len(b or b""))); self.end_headers(); self.wfile.write(b or b"")
    def do_POST(self): self.send_response(404); self.send_header("Content-Length", "0"); self.end_headers()
    def log_message(self, *a): print("asked:", self.path[:120], a[1] if len(a) > 1 else "", flush=True)
print(m["id"], m["version"], key[:8], len(apk), flush=True); http.server.ThreadingHTTPServer(("127.0.0.1", port), H).serve_forever()
