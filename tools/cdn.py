#!/usr/bin/env python3
"""Puts the files of a version on the mirror too (assets/mirror.txt, a Zipline server).

    tools/cdn.py FILE...            every file under its own name; what is there already is left alone
    tools/cdn.py --there FILE...    only look
    tools/cdn.py --away VERSION...  the files of old versions: says which; with CDN_SURE=yes it takes them away.
                                    Never those of the version in Cargo.toml, nor of a newer one

Computers ask GitHub what is new and believe only what is signed. The bundle itself they
take from the mirror when it has one of the right length, and go on from GitHub when the
mirror stops (astrad/src/update.rs). So the mirror can be late, slow or gone.

The token is made by the owner of the account (Zipline: the menu with one's name, "Copy
token"). It is read from CDN_TOKEN (a secret of the repository: .github/workflows/mirror.yml)
or, on a Mac, from the keychain, and is never shown:

    security add-generic-password -s astraos-cdn -a astraos -w
"""
import hashlib, http.client, json, os, re, subprocess, sys, time, urllib.parse
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RAW = os.environ.get("CDN_RAW") or open(ROOT + "/assets/mirror.txt").read().strip()
AT = urllib.parse.urlsplit(RAW)
PART = int(os.environ.get("CDN_PART") or 25_000_000)  # what the server and the network before it take at once
WHO = {"User-Agent": "astraOS-mirror"}
WAIT = float(os.environ.get("CDN_WAIT") or 5)

def line(): return (http.client.HTTPSConnection if AT.scheme == "https" else http.client.HTTPConnection)(AT.netloc, timeout=300)
def token():
    t = os.environ.get("CDN_TOKEN", "").strip()
    if not t and sys.platform == "darwin": t = subprocess.run(["security", "find-generic-password", "-s", "astraos-cdn", "-w"], capture_output=True, text=True).stdout.strip()
    return t or sys.exit("There is no token: see the beginning of tools/cdn.py")
def there(name):
    """How long the file is over there; None if it is not.
    (Never ask for a part of it: Zipline knows a file as soon as its last part has come, and when
    somebody wants a range of one that is not put together yet, the whole server falls over.)"""
    c = line(); c.request("HEAD", f"{AT.path}/{urllib.parse.quote(name)}", headers=WHO); r = c.getresponse(); n = r.getheader("Content-Length", ""); c.close()
    if r.status in (200, 404): return None if r.status == 404 else int(n) if n.isdigit() else -1
    raise OSError(f"{AT.netloc} answered {r.status}")
def api(how, path, key):
    c = line(); c.request(how, path, headers={**WHO, "Authorization": key}); r = c.getresponse(); t = r.read(); c.close()
    try: return r.status, json.loads(t)
    except ValueError: return r.status, None
def clear(name, key):
    """A server that stopped before the parts were together knows the name and has no file: nobody
    can get it, and the name is taken. Only what this program puts there is taken away."""
    if not re.fullmatch(r"astraOS-[0-9.]+(-aarch64)?\.(tnuup|iso)", name): return
    n, j = api("GET", f"/api/user/files/{urllib.parse.quote(name)}", key)
    if n != 200 or not isinstance(j, dict) or j.get("name") != name or not j.get("id"): return
    if working(name, key) or there(name) is not None: return
    n, _ = api("DELETE", f"/api/user/files/{urllib.parse.quote(j['id'])}", key); print(f"{name}: what was left of an earlier try is {'gone' if n == 200 else f'still there ({n})'}")
def working(name, key):
    """Its parts are being put together just now."""
    n, j = api("GET", "/api/user/files/incomplete", key)
    return n == 200 and isinstance(j, list) and any(x.get("status") == "PROCESSING" and ((x.get("metadata") or {}).get("file") or {}).get("filename") == name for x in j if isinstance(x, dict))
def total(f):
    h = hashlib.sha256()
    for b in iter(lambda: f.read(1 << 20), b""): h.update(b)
    return h.hexdigest()
def same(path, name):
    c = line(); c.request("GET", f"{AT.path}/{urllib.parse.quote(name)}", headers=WHO); r = c.getresponse(); a = total(r); c.close()
    with open(path, "rb") as f: return r.status == 200 and a == total(f)
def send(path, name, size, key):
    """One part after the other; each answer has the word for the next."""
    word = {}; edge = "astraos" + os.urandom(12).hex()
    head = f'--{edge}\r\nContent-Disposition: form-data; name="file"; filename="{name}"\r\nContent-Type: application/octet-stream\r\n\r\n'.encode(); tail = f"\r\n--{edge}--\r\n".encode()
    with open(path, "rb") as f:
        for a in range(0, size, PART):
            b = f.read(PART); last = a + len(b) == size
            c = line(); c.request("POST", "/api/upload/partial", head + b + tail, {**WHO, "Authorization": key, "Content-Type": f"multipart/form-data; boundary={edge}", "Content-Range": f"bytes {a}-{a + len(b) - 1}/{size}",
                "x-zipline-format": "name", "x-zipline-deletes-at": "never", "x-zipline-p-filename": urllib.parse.quote(name), "x-zipline-p-content-type": "application/octet-stream", "x-zipline-p-lastchunk": "true" if last else "false", "x-zipline-p-content-length": str(size), **word})
            r = c.getresponse(); t = r.read(); c.close()
            try: j = json.loads(t)
            except ValueError: j = {}
            if r.status != 200: raise OSError(f"{r.status} {j.get('error') or ''}".strip())
            # (older servers call the word an identifier)
            if j.get("partialToken"): word = {"x-zipline-p-token": j["partialToken"]}
            elif j.get("partialIdentifier"): word = {"x-zipline-p-identifier": j["partialIdentifier"]}
            elif not last: raise OSError("the server does not say how to go on")
            print(f"\r{name}: {(a + len(b)) * 100 // size} %", end="" if sys.stdout.isatty() and not last else "\n", flush=True)
def patient(name):
    """`there`, of a server that may be starting again."""
    for k in range(12):
        try: return there(name)
        except (OSError, http.client.HTTPException) as e:
            if k == 11: raise
            time.sleep(WAIT)
def put(path):
    name = os.path.basename(path); size = os.path.getsize(path); n = patient(name)
    if n is not None:
        print(f"{name}: is there already" if n == size else f"{name}: another one is there, of {n} bytes instead of {size}: delete it on the server first"); return n == size
    key = token()
    for again in range(3):
        try: clear(name, key); send(path, name, size, key); break
        except (OSError, http.client.HTTPException) as e:
            print(f"{name}: {e}")
            if again == 2 or str(e).startswith(("401", "403")): return False
            time.sleep(4 * WAIT * (again + 1))
    # the parts are put together after the last one has come
    for _ in range(120):
        if patient(name) == size: break
        time.sleep(WAIT)
    else: print(f"{name}: sent, but it does not appear"); return False
    ok = same(path, name); print(f"{name}: {'is there' if ok else 'is there, but it is not the same file: delete it on the server'}"); return ok
KINDS = [".tnuup", "-aarch64.tnuup", ".astraup", "-aarch64.astraup", "-freetnu.astraup", ".iso", "-aarch64.iso"]
def away(versions):
    """Old versions, by their exact names: nothing else of the account is looked at."""
    num = lambda v: [int(x) for x in (v.split(".") + ["0", "0"])[:3]]; now = os.environ.get("CDN_NOW") or re.search(r'(?m)^version = "([0-9.]+)"', open(ROOT + "/Cargo.toml").read())[1]
    for v in versions:
        if not re.fullmatch(r"[0-9]+(\.[0-9]+){1,2}", v): sys.exit(f"{v} is not a version")
        if num(v) >= num(now): sys.exit(f"{v} is not older than {now}: nothing was taken away")
    sure = os.environ.get("CDN_SURE") == "yes"; key = token() if sure else ""; left = 0; n = 0
    for v in versions:
        for name in (f"astraOS-{v}{k}" for k in KINDS):
            size = patient(name)
            if size is None: continue
            left += size; n += 1
            if not sure: print(f"{name}: {size / 1e6:.0f} MB"); continue
            k, j = api("GET", f"/api/user/files/{urllib.parse.quote(name)}", key)
            if k != 200 or not isinstance(j, dict) or j.get("name") != name or not j.get("id"): print(f"{name}: the server does not say which one it is ({k})"); return False
            k, _ = api("DELETE", f"/api/user/files/{urllib.parse.quote(j['id'])}", key)
            if k != 200: print(f"{name}: it is still there ({k})"); return False
            print(f"{name}: gone")
    print(f"{n} files, {left / 1e9:.1f} GB {'taken away' if sure else 'could go'}"); return True
def main():
    a = sys.argv[1:]
    if not a or a[0] in ("-h", "--help"): print(__doc__); return
    if a[0] == "--there":
        for p in a[1:]: print(f"{os.path.basename(p)}: {there(os.path.basename(p))}")
        return
    if a[0] == "--away": sys.exit(not away(a[1:]))
    ok = True
    for p in a:
        try: ok = put(p) and ok
        except (OSError, http.client.HTTPException) as e: print(f"{os.path.basename(p)}: {e}"); ok = False
    sys.exit(not ok)
if __name__ == "__main__": main()
