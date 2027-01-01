#!/usr/bin/env python3
"""Tries tools/cdn.py on a server that behaves like Zipline, its faults too:

- it knows a file as soon as the last part has come, and puts the parts together afterwards
- it falls over when somebody wants a range of a file that is not put together, and what
  it was doing then is lost: the name stays taken and there is no file

    python3 tools/test_cdn.py
"""
import http.server, json, os, re, subprocess, sys, tempfile, threading, time
HERE = os.path.dirname(os.path.abspath(__file__)); KEY = "a-word-for-the-test"

class Zipline:
    def __init__(self): self.rows, self.data, self.parts, self.falls, self.down, self.gone = {}, {}, {}, 0, 0.0, []
    def fall(self): self.falls += 1; self.down = time.time() + 0.6; self.parts.clear(); [r.update(status="PENDING") for r in self.rows.values() if r["status"] == "PROCESSING"]
    def join(self, name, b):
        r = self.rows[name]; time.sleep(0.5)
        if r["status"] == "PROCESSING" and self.rows.get(name) is r: self.data[name] = b; r["status"] = "COMPLETE"

def serve(z, trip):
    class H(http.server.BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"
        def log_message(self, *a): pass
        def say(self, n, b=b"", **h):
            self.send_response(n); [self.send_header(k.replace("_", "-"), v) for k, v in h.items()]; self.send_header("Content-Length", h.pop("size", None) or str(len(b))) if "Content_Length" not in h else None; self.end_headers()
            if self.command != "HEAD": self.wfile.write(b)
        def up(self):
            if time.time() < z.down: self.rfile.read(int(self.headers.get("Content-Length") or 0)); self.say(502, b"error code: 502"); return False
            return True
        def mine(self):
            if self.headers.get("Authorization") == KEY: return True
            self.say(401, b"{}"); return False
        def do_HEAD(self): self.do_GET()
        def do_GET(self):
            if not self.up(): return
            if self.path == "/api/user/files/incomplete": return self.mine() and self.say(200, json.dumps([{"status": r["status"], "metadata": {"file": {"id": r["id"], "filename": n}}} for n, r in z.rows.items()]).encode())
            if self.path.startswith("/api/user/files/"): n = self.path.rsplit("/", 1)[1]; r = z.rows.get(n); return self.mine() and (self.say(200, json.dumps({"id": r["id"], "name": n}).encode()) if r else self.say(404, b"{}"))
            n = self.path.rsplit("/", 1)[1]
            if n not in z.rows: return self.say(404, b"no")
            if self.headers.get("Range") and n not in z.data: z.fall(); return self.say(500, b"{}")
            if n not in z.data: return self.say(404, b"no")
            self.say(200, z.data[n])
        def do_DELETE(self):
            if not self.up() or not self.mine(): return
            i = self.path.rsplit("/", 1)[1]; n = next((n for n, r in z.rows.items() if r["id"] == i), None)
            if n: del z.rows[n]; z.data.pop(n, None); z.gone.append(n)
            self.say(200 if n else 404, b"{}")
        def do_POST(self):
            if not self.up(): return
            b = self.rfile.read(int(self.headers["Content-Length"]))
            if not self.mine(): return
            a, e, size = map(int, re.match(r"bytes (\d+)-(\d+)/(\d+)", self.headers["Content-Range"]).groups()); name = self.headers["x-zipline-p-filename"]; body = b.split(b"\r\n\r\n", 1)[1].rsplit(b"\r\n--", 1)[0]
            if a: w = self.headers.get("x-zipline-p-token")
            else: w = f"w{time.time()}"; z.parts[w] = b""
            if w not in z.parts or len(z.parts[w]) != a or len(body) != e - a + 1: return self.say(400, b'{"error":"no such upload"}')
            z.parts[w] += body
            if trip and trip[0] == a: trip.pop(0); z.fall(); return self.say(502, b"error code: 502")
            if e == size - 1:
                if name in z.rows: return self.say(400, b'{"error":"the name is taken"}')
                z.rows[name] = {"id": f"id{len(z.rows)}", "status": "PROCESSING"}; threading.Thread(target=z.join, args=(name, z.parts.pop(w)), daemon=True).start()
            self.say(200, json.dumps({"partialToken": w}).encode())
    s = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H); threading.Thread(target=s.serve_forever, daemon=True).start(); return s

def go(z, files, trip=(), **more):
    s = serve(z, list(trip)); e = {**os.environ, "CDN_RAW": f"http://127.0.0.1:{s.server_port}/raw", "CDN_TOKEN": KEY, "CDN_PART": "1000", "CDN_WAIT": "0.1", "CDN_NOW": "9.9.9", **more}
    r = subprocess.run([sys.executable, HERE + "/cdn.py", *files], env=e, capture_output=True, text=True, timeout=60); s.shutdown(); assert KEY not in r.stdout + r.stderr; assert "Traceback" not in r.stderr, r.stderr; return r.returncode, r.stdout

with tempfile.TemporaryDirectory() as d:
    b = os.urandom(3500); f = d + "/astraOS-9.9.9.tnuup"; open(f, "wb").write(b); n = os.path.basename(f)
    z = Zipline(); c, o = go(z, [f]); assert c == 0 and z.data[n] == b and z.falls == 0, o
    c, o = go(z, [f]); assert c == 0 and "is there already" in o and not z.gone, o
    z = Zipline(); c, o = go(z, [f], [2000]); assert c == 0 and z.data[n] == b and z.falls == 1, o  # it falls over in between
    z = Zipline(); z.rows[n] = {"id": "old", "status": "PENDING"}; c, o = go(z, [f]); assert c == 0 and z.gone == [n] and z.data[n] == b and z.falls == 0, o  # what an earlier try left
    g = d + "/notes.txt"; open(g, "w").write("x"); z = Zipline(); z.rows["notes.txt"] = {"id": "old", "status": "PENDING"}; c, o = go(z, [g]); assert c == 1 and not z.gone, o  # not ours
    z = Zipline(); z.rows[n] = {"id": "o", "status": "COMPLETE"}; z.data[n] = b"other"; c, o = go(z, [f]); assert c == 1 and z.data[n] == b"other" and not z.gone, o  # another file with the name
    def full():
        z = Zipline()
        for i, x in enumerate(["astraOS-9.8.iso", "astraOS-9.8-aarch64.iso", "astraOS-9.8.1.iso", "astraOS-9.9.9.iso", "photo.jpg"]): z.rows[x] = {"id": f"i{i}", "status": "COMPLETE"}; z.data[x] = b"x" * 9
        return z
    z = full(); c, o = go(z, ["--away", "9.8"]); assert c == 0 and not z.gone and "2 files" in o, o  # only says
    z = full(); c, o = go(z, ["--away", "9.8"], CDN_SURE="yes"); assert c == 0 and sorted(z.gone) == ["astraOS-9.8-aarch64.iso", "astraOS-9.8.iso"] and len(z.rows) == 3, o
    for w in ("9.9.9", "10.0", "9.8*", ""): z = full(); c, o = go(z, ["--away", "9.8", w], CDN_SURE="yes"); assert c != 0 and not z.gone, (w, o)  # neither the newest nor what is no version
print("cdn: 9 of 9")
