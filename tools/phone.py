#!/usr/bin/env python3
"""Signs MyAstra or MeChat for Android as it comes from the runners (unsigned) and checks it.

    python3 tools/phone.py UNSIGNED.apk OUT

The one from the site (…-web-…) must not ask for what Play Protect blocks in
apps from a browser: then it is not signed. The full one is MyAstra-full-V.apk. MeChat is
known by its name inside, and never asks for any of it.
"""
import glob, os, re, subprocess, sys, zipfile
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); HOME = os.path.expanduser("~"); KEYS = os.environ.get("ASTRA_KEYS") or ROOT + "/keys"
def newest(p): l = sorted(glob.glob(p)); return l[-1] if l else sys.exit("not here: " + p)
def main():
    if len(sys.argv) != 3: sys.exit(__doc__)
    apk, out = sys.argv[1:]; t = newest(HOME + "/Library/Android/sdk/build-tools/*"); env = {**os.environ, "JAVA_HOME": os.environ.get("JAVA_HOME") or newest(HOME + "/Library/Java/JavaVirtualMachines/jdk-17*") + "/Contents/Home"}
    b = subprocess.run([t + "/aapt2", "dump", "badging", apk], check=True, capture_output=True, text=True).stdout; chat = "name='it.astraos.mechat'" in b.split("\n")[0]
    if "application-debuggable" in b: sys.exit("this one is only for trying out")
    v = open(ROOT + ("/phone/mechat" if chat else "/phone") + "/version.txt").read().strip(); os.makedirs(out, exist_ok=True); web = "-web-" in os.path.basename(apk)
    if f"versionName='{v}'" not in b: sys.exit("this is not version " + v)
    if not web and "-full-" not in os.path.basename(apk): sys.exit("which of the two is it?")
    x = subprocess.run([t + "/aapt2", "dump", "xmltree", "--file", "AndroidManifest.xml", apk], check=True, capture_output=True, text=True).stdout; bad = sorted(set(re.findall(r"BIND_NOTIFICATION_LISTENER_SERVICE|BIND_ACCESSIBILITY_SERVICE|(?:READ|RECEIVE)_SMS", x)))
    if not chat and "it.astraos.my" not in x: sys.exit("this is not MyAstra")
    if chat and b"MIT OR Apache-2.0" not in zipfile.ZipFile(apk).read("assets/licences.txt"): sys.exit("the licences of the engine are missing")
    if web and bad: sys.exit("Play Protect would block it: " + ", ".join(bad))
    if not web and len(bad) != 2: sys.exit("the full one is not full")
    to = f"{out}/MeChat-{'' if web else 'full-'}{v}.apk" if chat else f"{out}/MyAstra-{'' if web else 'full-'}{v}.apk"; mid = to + ".aligned"
    subprocess.run([t + "/zipalign", "-f", "-P", "16", "4", apk, mid], check=True)
    subprocess.run([t + "/apksigner", "sign", "--ks", KEYS + "/astraos-android.jks", "--ks-key-alias", "myastra", "--ks-pass", "file:" + KEYS + "/astraos-android-pass.key", "--out", to, mid], check=True, env=env); os.remove(mid)
    r = subprocess.run([t + "/apksigner", "verify", "--verbose", "--print-certs", to], check=True, env=env, capture_output=True, text=True).stdout
    for l in r.split("\n"):
        if re.search(r"^Verifies|v[23] scheme|SHA-256 digest", l): print(l)
    b = subprocess.run([t + "/aapt2", "dump", "badging", to], capture_output=True, text=True).stdout; print(b.split("\n")[0]); print(to, os.path.getsize(to)); [os.remove(p) for p in glob.glob(to + ".idsig")]
if __name__ == "__main__": main()
