#!/usr/bin/env python3
"""Makes the drivers ready to lay on a phone: drivers.py BASE OUT

The values that a driver has for Android (NAME/LAYER/overlay/TARGET/res) become small packages without code, in
OUT/NAME/LAYER/overlay/TARGET.apk; all the rest is copied. BASE is what mobile/rom/get.sh fetched (its keys are used, which
everybody has); android.jar comes from ANDROID_HOME.
"""
import os, pathlib, re, shutil, subprocess, sys, json, concurrent.futures as cf
H = pathlib.Path(__file__).resolve().parent
def run(*a):
    r = subprocess.run([str(x) for x in a], text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    if r.returncode: raise SystemExit(f"{a[0]}: {r.stdout[-1500:]}")
    return r.stdout
def main(base, out):
    sdk = pathlib.Path(os.environ["ANDROID_HOME"]); num = lambda p: [int(x) for x in "".join(c if c.isdigit() else " " for c in p.name).split()] or [0]
    jar = max((p for p in (sdk / "platforms").glob("android-*") if (p / "android.jar").exists()), key=num) / "android.jar"; bt = max((sdk / "build-tools").iterdir(), key=num); k = base / "tools/build/make/target/product/security"
    if out.exists(): shutil.rmtree(out)
    todo = []
    for c in sorted(H.glob("*/driver.json")):
        d = c.parent; shutil.copytree(d, out / d.name, ignore=shutil.ignore_patterns("res"))
        order = [l["layer"] for l in json.loads(c.read_text())["use"]]
        for r in sorted(d.glob("*/overlay/*/res")): t, layer = r.parent.name, r.parents[2].name; todo.append((r, d.name, layer, t, 100 + 10 * order.index(layer)))
    # what may be replaced in these stands under a name, and without it Android takes nothing of ours
    names = {"com.android.wifi.resources": "WifiCustomization", "com.android.connectivity.resources": "ServiceConnectivityResourcesConfig", "com.android.networkstack.tethering": "TetheringConfig"}
    def one(x):
        r, n, layer, t, pri = x; w = out / n / layer / "overlay" / t; w.mkdir(parents=True, exist_ok=True); m = w / "AndroidManifest.xml"; pkg = f"it.astraos.driver.{n}.{layer}.{t}".lower().replace("-", "_"); pkg = re.sub(r"\.(?=\d)", ".x", pkg)  # a part of such a name begins with a letter
        named = f' android:targetName="{names[t]}"' if t in names else ""
        m.write_text(f'<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="{pkg}"><application android:hasCode="false" /><overlay android:targetPackage="{t}"{named} android:isStatic="true" android:priority="{pri}" /></manifest>')
        run(bt / "aapt2", "compile", "--dir", r, "-o", w / "r.zip"); run(bt / "aapt2", "link", "-I", jar, "--manifest", m, "--min-sdk-version", 36, "--target-sdk-version", 36, "--no-resource-deduping", "-o", w / "u.apk", w / "r.zip")
        run(bt / "zipalign", "-f", "4", w / "u.apk", w / "z.apk"); a = w.parent / f"{t}.apk"; run(bt / "apksigner", "sign", "--key", k / "testkey.pk8", "--cert", k / "testkey.x509.pem", "--v4-signing-enabled", "false", "--out", a, w / "z.apk"); shutil.rmtree(w); return a
    with cf.ThreadPoolExecutor(4) as ex: made = list(ex.map(one, todo))
    print(len(made), "packages of values,", len(list(out.glob("*/driver.json"))), "drivers; values against", jar.parent.name)
if __name__ == "__main__": main(pathlib.Path(sys.argv[1]).resolve(), pathlib.Path(sys.argv[2]).resolve())
