#!/usr/bin/env python3
"""A Market for the pretended phone (walk.sh): market.py ORBITA.apkg PORT. It has one app of astraOS, and what is in the same
package once more as a plain app for Android; and it speaks for Google Play, too (Shop.kt, pretended): the same app in two parts
(ORBITA.apkg.part, from app.sh). Not the server: only what the pages ask for."""
import base64, hashlib, http.server, json, os, struct, sys, threading, time, urllib.parse
HERE = os.path.dirname(os.path.abspath(__file__)); f = open(sys.argv[1], "rb").read(); port = int(sys.argv[2])
assert f[:6] == b"APKGP\n"; n = struct.unpack("<I", f[6:10])[0]; head = json.loads(f[10:10 + n]); m = head.get("manifest", head); key = f[-96:-64].hex()
e = next(x for x in head["files"] if x["name"] == "app.apk"); apk = f[10 + n + e["at"]:][:e["len"]]
sha = lambda b: hashlib.sha256(b).hexdigest(); icon = lambda k: "/pic/%s.png" % k; base = "http://localhost:%d" % port
ours = {"id": m["id"], "name": m["name"], "author": "astraOS", "about": m.get("about", ""), "icon": icon("weather"), "version": m["version"], "size": len(f), "sum": sha(f), "key": key, "file": "/orbita.apkg", "long": "Stars, planets and what you saw of them, night after night.", "shots": ["/pic/weather.png"], "allow": ["network", "camera", "notes"]}
# (the plain one has another name on its icon, but it is the same package: so one is taken away before the other is fetched)
droid = {"id": "it.astraos.orbita", "name": "Orbita for Android", "by": "Anna", "about": "The same, as an app for Android.", "icon": icon("clock"), "version": "1.0", "code": 1, "size": len(apk), "sum": sha(apk), "file": base + "/orbita.apk", "licence": "GPL-3.0-or-later", "may": ["INTERNET", "CAMERA"], "but": ["NonFreeNet"], "long": "<p>Looks <b>up</b>.</p>"}
bad = dict(droid, id="org.example.other", name="Not what it says", icon=icon("notes"))
# (Google Play: names made up, pictures ours)
def play(id, name, by, about, pic, **more): return dict({"id": id, "name": name, "by": by, "about": about, "icon": icon(pic), "version": "4.2.0", "price": "", "code": 42, "size": 48 << 20, "file": "play", "sum": "play", "no": "", "stars": 4.6, "rated": 1, "many": "10M+", "long": about + "<br><br>Made up for trying out.", "notes": "Small things, better.", "shots": ["/pic/photos.png", "/pic/maps.png"], "may": ["android.permission.INTERNET", "android.permission.CAMERA"], "but": ["GMS", "Ads", "Buys"], "site": "https://example.org"}, **more)
part = open(sys.argv[1] + ".part", "rb").read() if os.path.exists(sys.argv[1] + ".part") else b""
apps = [play("it.astraos.orbita", "Orbita in parts", "Anna", "The same once more, as Google Play has it.", "maps", version="1.0", code=1, size=len(apk) + len(part)), play("com.example.lumen", "Lumen Camera", "Lumen Labs", "Photos with the light of the evening.", "camera"), play("com.example.pages", "Pagina", "Bookish", "Your books, on every device.", "books"), play("com.example.notes", "Foglio", "Studio Riva", "Notes that find themselves again.", "notes", price="€ 4,99", no="paid", file=""), play("com.example.talk", "Parla", "Voci", "Languages, ten minutes a day.", "translate"), play("com.example.gone", "Only elsewhere", "Far Away", "Not offered here.", "voice", no="country", file="")]
games = [play("com.example.mate", "Mate in Two", "Torre", "Chess for the train.", "chess"), play("com.example.blocks", "Blocchi", "Quadra", "Falling, turning, gone.", "games")]
less = lambda o: {k: v for k, v in o.items() if k in ("id", "name", "by", "author", "about", "icon", "version", "code", "size", "price")}
pages = {"/play/app/" + a["id"]: a for a in apps + games}; pages["/play/home"] = {"apps": [less(a) for a in apps], "games": [less(a) for a in games]}; pages["/play/updates"] = []; pages["/play/find"] = {"apps": [less(a) for a in apps]}; pages["/play/cat/games"] = {"apps": [less(a) for a in games]}
pages["/play/files/it.astraos.orbita"] = [{"id": "it.astraos.orbita", "code": 1, "parts": [{"name": n, "url": base + u, "size": len(b), "sum": sha(b)} for n, u, b in [("base", "/orbita.apk", apk), ("config.xxhdpi", "/orbita.part", part)] if b]}]
pages["/api/market/apps"] = [less(ours)]; pages["/api/droid/find"] = {"apps": [less(droid), less(bad)]}; pages["/api/droid/list/games"] = {"apps": [less(droid)]}
# who it is, with a picture; and a site that lets people in with their astraID
pages["/api/id/me"] = {"id": "anna", "name": "Anna", "mail": "anna@example.com", "face": "data:image/jpeg;base64," + base64.b64encode(open(os.path.join(HERE, "../../assets/faces/daisy.jpg"), "rb").read()).decode()}
pages["/api/enter/site"] = {"name": "Bici", "home": base, "known": False}
# the line on which the devices of one astraID hear each other. It looks at nothing, and could not: what they say is closed.
lines = {}; shut = threading.Lock()
def frame(op, b): n = len(b); return bytes([0x80 | op]) + (bytes([n]) if n < 126 else b"\x7e" + struct.pack(">H", n) if n < 65536 else b"\x7f" + struct.pack(">Q", n)) + b
def tell(i, op, b):
    with shut: l = lines.get(i)
    if l:
        with l["one"]:
            try: l["out"].write(frame(op, b)); l["out"].flush()
            except OSError: pass
def who():
    with shut: all = [(i, l["about"]) for i, l in lines.items()]
    for i, _ in all: tell(i, 1, json.dumps({"t": "who", "me": i, "now": int(time.time() * 1000), "all": [a for j, a in all if j != i]}).encode())
def live(h, token, key):
    i = hashlib.sha256(token.encode()).hexdigest()[:16]; pc = token != "t"; h.wfile.write(("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: %s\r\n\r\n" % base64.b64encode(hashlib.sha1((h.headers["Sec-WebSocket-Key"] + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").encode()).digest()).decode()).encode()); h.wfile.flush(); me = {"out": h.wfile, "one": threading.Lock(), "about": {"id": i, "name": token if pc else "Galaxy", "kind": "computer" if pc else "phone", "key": key}}
    with shut: lines[i] = me
    who(); print("line:", token, i, flush=True); r = h.rfile
    try:
        while True:
            a = r.read(2)
            if len(a) < 2: break
            n = a[1] & 127; n = struct.unpack(">H", r.read(2))[0] if n == 126 else struct.unpack(">Q", r.read(8))[0] if n == 127 else n; m = r.read(4); b = r.read(n); k = (m * (n // 4 + 1))[:n]; b = (int.from_bytes(b, "big") ^ int.from_bytes(k, "big")).to_bytes(n, "big"); op = a[0] & 15
            if op == 8: break
            if op == 9: tell(i, 10, b)
            if op == 2 and n > 16: tell(b[:16].decode(), 2, i.encode() + b[16:])
            if op == 1:
                v = json.loads(b); to = v.pop("to", None); v["from"] = i
                if to: tell(to, 1, json.dumps(v).encode())
    except (OSError, ValueError, struct.error) as e: print("line:", token, e, flush=True)
    with shut:
        if lines.get(i) is me: del lines[i]
    print("line over:", token, flush=True); who()
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        p = urllib.parse.urlparse(self.path).path; b = None; kind = "application/json"
        if p == "/api/live": self.close_connection = True; return live(self, self.headers.get("Authorization", "").removeprefix("Bearer "), urllib.parse.parse_qs(urllib.parse.urlparse(self.path).query).get("key", [""])[0])
        if p == "/orbita.apkg": b, kind = f, "application/octet-stream"
        elif p == "/orbita.apk": b, kind = apk, "application/octet-stream"
        elif p == "/orbita.part": b, kind = part, "application/octet-stream"
        elif p == "/back": b, kind = ("<title>Bici</title><h1>" + ("Ciao Anna" if "code=c0de" in self.path and "state=s1" in self.path else "Nobody") + "</h1>").encode(), "text/html"
        elif p.startswith("/pic/"): b, kind = open(os.path.join(HERE, "../../assets/icons/png", os.path.basename(p)), "rb").read(), "image/png"
        else: v = {"/api/market/home": {"first": [less(ours)], "new": [], "top": [less(ours)], "ours": []}, "/api/droid/home": {"first": [less(droid), less(bad)], "new": [less(droid)], "fresh": []}, "/api/market/app/" + ours["id"]: ours, "/api/droid/app/" + droid["id"]: droid, "/api/droid/app/" + bad["id"]: bad, "/api/market/updates": [], "/api/droid/updates": []}.get(p, pages.get(p)); b = None if v is None else json.dumps(v).encode()
        self.send_response(404 if b is None else 200); self.send_header("Content-Type", kind); self.send_header("Content-Length", str(len(b or b""))); self.end_headers(); self.wfile.write(b or b"")
    def do_POST(self):
        w = self.rfile.read(int(self.headers.get("Content-Length") or 0)); b = json.dumps({"code": "c0de"} if self.path == "/api/enter/yes" else {}).encode() if self.path in ("/api/enter/yes", "/api/id/me") else b'{"at":0,"items":[],"clash":[]}' if self.path == "/api/sync" else b""
        if self.path == "/api/enter/yes": print("enter:", w.decode()[:300], flush=True)
        self.send_response(200 if b else 404); self.send_header("Content-Type", "application/json"); self.send_header("Content-Length", str(len(b))); self.end_headers(); self.wfile.write(b)
    do_PUT = do_POST
    def log_message(self, *a): print("asked:", self.path[:120], a[1] if len(a) > 1 else "", flush=True)
print(m["id"], m["version"], key[:8], len(apk), flush=True); http.server.ThreadingHTTPServer(("127.0.0.1", port), H).serve_forever()
