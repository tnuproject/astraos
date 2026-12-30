#!/usr/bin/env python3
"""astraOS as one more system in OneOS: port.py [vold|sets|card] ONEOS ...

OneOS (https://github.com/fahadalijaved/OneOS, Apache-2.0) starts a second Android on a Galaxy, beside One UI and on its
kernel and drivers. Nothing of it is kept here: get.sh fetches it as it was published, and this puts in what is astraOS's:
its image, the set of patched files that OneOS's own scripts make from that image, and the drivers of the phone.
Parts of its session scripts come from OneLineage, whose author allowed OneOS alone to publish them: what is built with
this is for trying on one's own phone, and is not handed on (README.md).

  port.py vold  ONEOS SYSTEM.IMG            before scripts/make-overlays.sh: our build of vold, and what this Android has different
  port.py sets  ONEOS SYSTEM.IMG GZ ROM.JSON OEM_DIR OVERLAYS     after it: everything else
  port.py card  APP.APK GZ ROM.JSON DEVICE TO      build.json, for Astraify
"""
import hashlib, json, os, re, subprocess, sys, tarfile
H = os.path.dirname(os.path.abspath(__file__)); BASE = json.load(open(f"{H}/base.json"))
CORE = "app-android/core/model/src/main/kotlin/com/fahadali/oneos/core/model/"; ROOT = "app-android/core/root/src/main/kotlin/com/fahadali/oneos/core/root/"; UI = "app-android/app/src/full/kotlin/com/fahadali/oneos/ui/"; SH = "app-android/app/src/full/assets/root/oneos_root.sh"

def sha(p):
    h = hashlib.sha256()
    with open(p, "rb") as f:
        while b := f.read(1 << 20): h.update(b)
    return h.hexdigest()

class Text:
    """A file of OneOS. Every place has to be there exactly as often as expected: with another version it stops instead of guessing."""
    def __init__(s, top, p): s.p = os.path.join(top, p); s.t = open(s.p, encoding="utf-8").read()
    def sub(s, a, b, n=1, rx=False):
        k = len(re.findall(a, s.t, re.M)) if rx else s.t.count(a)
        if k != n: sys.exit(f"{s.p}: {k} times instead of {n}: {a[:120]}")
        s.t = re.sub(a, b, s.t, flags=re.M) if rx else s.t.replace(a, b); return s
    def twin(s, a, *words, n=1):
        """The line that has `a` once more below it, with other words."""
        out = []; k = 0
        for l in s.t.split("\n"):
            out.append(l)
            if a in l:
                k += 1; m = l
                for x, y in words: m = m.replace(x, y)
                if m == l: sys.exit(f"{s.p}: nothing to change in: {l[:120]}")
                out.append(m)
        if k != n: sys.exit(f"{s.p}: {k} times instead of {n}: {a[:120]}")
        s.t = "\n".join(out); return s
    def save(s): open(s.p, "w", encoding="utf-8").write(s.t)

def dump(img, what, to): subprocess.run([shutil_which("debugfs"), "-R", f"dump {what} {to}", img], stderr=subprocess.DEVNULL, stdout=subprocess.DEVNULL); return open(to, "rb").read() if os.path.exists(to) else b""
def shutil_which(n):
    import shutil; return shutil.which(n) or f"/usr/sbin/{n}"

def vold(top, img):
    """OneOS has the guest's own vold answer to the name "gvld", so that One UI's can stay and one gets back without a restart.
    It knows the builds one by one. Ours is Google's plain Android: the three places are looked for, and have to be the only ones."""
    w = os.path.join(top, "tools-astra"); os.makedirs(w, exist_ok=True); v = dump(img, "/system/bin/vold", f"{w}/vold"); s = dump(img, "/system/lib64/service.incremental.so", f"{w}/service.incremental.so"); crash = None
    for name, f in (("crashrecovery-google.apex", "com.google.android.crashrecovery.apex"), ("crashrecovery-aosp.apex", "com.android.crashrecovery.apex"), ("crashrecovery-aosp.capex", "com.android.crashrecovery.capex"), ("crashrecovery-google.capex", "com.google.android.crashrecovery.capex")):
        if d := dump(img, f"/system/apex/{f}", f"{w}/{name}"): crash = (name, hashlib.sha256(d).hexdigest())
    def only(d, b):
        i = d.find(b); return i if i >= 0 and d.find(b, i + 1) < 0 else None
    a, b, c = only(v, b"\0vold\0"), only(v, bytes.fromhex("b3060036")), only(s, b"\0vold\0"); print("vold", len(v), a, b, "| service.incremental.so", len(s), c, "|", crash)
    if None in (a, b, c) or not crash: print("::warning::vold is not as expected: the way back to One UI needs a restart"); return
    h = lambda d: hashlib.sha256(d).hexdigest(); t = Text(top, "scripts/make-overlays.sh")
    t.sub("BUILDS = [\n", f'BUILDS = [\n    ("astraOS Mobile", {{ "vold": "{h(v)}", "service.incremental.so": "{h(s)}", "{crash[0]}": "{crash[1]}" }}, [("vold", {a:#x}, NAME), ("vold", {b:#x}, TRY_START), ("service.incremental.so", {c:#x}, NAME)]),\n').save()

def newer(top):
    """What changed in Android 17's second quarter (QPR2), which OneOS's patches do not know yet."""
    P = "switcher/patches/"
    # setLockCredentialInternal(credential, old, user, tied) has flags at the end; the hooks use the first three only
    Text(top, P + "guest_no_gatekeeper.py").sub('LockscreenCredential;IZ(?:ZI)?\\)Z$")', 'LockscreenCredential;IZ(?:Z?I)?\\)Z$")').save()
    Text(top, P + "guest_local_lock.py").sub("""    except Skip:
        s_i, s_end, s_locals = method(lines, "setLockCredentialInternal", f"({CRED}{CRED}IZZI)Z", rel)
""", """    except Skip:
        try: s_i, s_end, s_locals = method(lines, "setLockCredentialInternal", f"({CRED}{CRED}IZI)Z", rel)
        except Skip: s_i, s_end, s_locals = method(lines, "setLockCredentialInternal", f"({CRED}{CRED}IZZI)Z", rel)
""").save()
    # Policy.build() here was compiled with other registers: "no seinfo" and "no packages" are looked for at the xor that brings
    # them together. If it is another shape once more, it is shown.
    Text(top, P + "oneui_mmac_empty_signer.py").sub("    found = list(A18_SHAPE.finditer(bsrc))\n", r"""    found = list(A18_SHAPE.finditer(bsrc)) or list(re.finditer(
        r"->isEmpty\(\)Z\n()()()\n    move-result \w+\n\n(?=    xor-int/2addr \w+, (\w+)\n)(    xor-int/2addr (?P<own>\w+), \w+\n(?:(?!\.end method)[\s\S]){0,900}?Only seinfo tag XOR)", bsrc))
    if len(found) != 1: sys.stderr.write(bsrc[max(bsrc.find(" build()"), 0):][:3500] + "\n")
""").sub('    pkg_empty = m.group(4)\n', '    pkg_empty = m.group(4); own = m.groupdict().get("own") or "p0"\n').sub('f"    if-eqz p0, :oneos_mmac_keep', 'f"    if-eqz {own}, :oneos_mmac_keep').sub('"    const/4 p0, 0x0\\n\\n    return-object p0\\n\\n    :oneos_mmac_keep\\n")', 'f"    const/4 {own}, 0x0\\n\\n    return-object {own}\\n\\n    :oneos_mmac_keep\\n")').save()

def sets(top, img, gz, rom, oem, over):
    rom = json.load(open(rom)); ver = rom["version"]; ID, SET = "astraos27", "astraos"
    # ---- the drivers of the phone, as one file beside OneOS's scripts
    A = os.path.join(top, "switcher/assets"); dev = next(l.split("=", 1)[1].strip() for l in open(f"{oem}/oem.prop") if l.startswith("ro.astraos.device="))
    def plain(i): i.uid = i.gid = 0; i.uname = i.gname = "root"; i.mtime = 0; i.mode = 0o755 if i.isdir() else 0o644; return i if i.isdir() or i.isfile() else None
    with tarfile.open(f"{A}/astraos_oem.tar", "w", format=tarfile.USTAR_FORMAT) as t:
        for n in sorted(os.listdir(oem)):
            if n != "lost+found": t.add(f"{oem}/{n}", n, filter=plain)
    open(f"{A}/astraos_oem.sh", "w").write(open(f"{H}/astraos_oem.sh").read())
    Text(top, "switcher/assets/guest_prepare.sh").sub('\nif [ -n "$OEM_FILES" ]; then\n', '\n# astraOS: the drivers of this phone\n[ -f "$STAGE/astraos_oem.sh" ] && { ASTRA=lay; . "$STAGE/astraos_oem.sh"; }\nif [ -n "$OEM_FILES" ]; then\n').save()
    Text(top, "switcher/assets/guest_props.sh").sub('        for f in $ROOTPARTS; do\n            [ -f "$f" ]', '        [ -f "$STAGE/astraos_oem.sh" ] && { ASTRA=props; . "$STAGE/astraos_oem.sh"; }\n        for f in $ROOTPARTS; do\n            [ -f "$f" ]').save()
    more = ["astraos_oem.sh", "astraos_oem.tar"]
    # ---- the set: what make-overlays.sh made, of the files that the LineageOS set has too (plain Android as well)
    m = Text(top, CORE + "PackageSets.kt"); left = {"tethering_payload.img", "cellbroadcast_payload.img"}; guest = f"{A}/guest_manager.apk"; os.path.exists(guest) and open(f"{over}/OneOSGuest.apk", "wb").write(open(guest, "rb").read()); have = {n for n in os.listdir(over) if os.path.isfile(f"{over}/{n}")} - left
    root = Text(top, SH); known = re.search(r'^SET_LINEAGE="([^"]*)"$', root.t, re.M)[1].split(); more_ = ["libcameracompatbilityinfo_patched.so"]; known += [n for n in more_ if n in have]; names = [n for n in known if n in have]; print("of the LineageOS set, not made from our image:", [n for n in known if n not in have]); print("made, and in no list:", sorted(have - set(known)))
    need = {"services_patched.jar", "framework_patched.jar", "guards.txt", "libcamera_client_patched.so", "telephony-common_patched.jar", "art_payload.img", "runtime_payload.img", "OneOSGuest.apk"}
    if need - set(names): sys.exit(f"missing in {over}: {sorted(need - set(names))}")
    for n in os.listdir(over):
        if n not in names and n not in left: print("left out:", n); os.remove(f"{over}/{n}")
    apk = "app-android/packages/"; sums = {n: sha(f"{over}/{n}") for n in sorted(names)}; open(os.path.join(top, apk, f"{SET}.sha256"), "w").write(f"# OneOS package set {SET}: astraOS {ver}, made by scripts/make-overlays.sh\n" + "".join(f"{h}  {n}\n" for n, h in sums.items())); open(os.path.join(top, apk, f"{SET}.guards.txt"), "w").write(open(f"{over}/guards.txt").read())
    s = Text(top, apk + "series.txt"); s.t = s.t.rstrip("\n") + f"\n{SET} {SET}\n"; s.save(); size = sum(os.path.getsize(f"{over}/{n}") for n in names); src = os.path.relpath(over, top); ours = ", ".join(f'"{n}"' for n in names)
    m.twin('    const val ID_LINEAGE = "lineage"', ("ID_LINEAGE", "ID_ASTRAOS"), ("lineage", SET)).sub(" LINEAGE, ONEUI95,", " LINEAGE, ASTRAOS, ONEUI95,")
    m.sub("    val ONEUI95 = PackageSet(\n", f'    /** astraOS Mobile (https://github.com/tnuproject/astraos, mobile/oneos). */\n    val ASTRAOS = LINEAGE.copy(id = ID_ASTRAOS, imageId = Images.ID_ASTRAOS, sourceDir = "{src}", files = LINEAGE.files.filter {{ it.name in setOf({ours}) }}{"".join(f" + PackageFile({json.dumps(n)}, FileRole.GUARD_LIBRARY)" for n in more_ if n in names)}, approxBytes = {size}L)\n\n    val ONEUI95 = PackageSet(\n').save()
    # ---- the image
    q = lambda x: json.dumps(x).replace("$", "\\$"); i = Text(top, CORE + "Images.kt"); i.sub("ORIGINOS, LINEAGE, ONEUI,", "ORIGINOS, LINEAGE, ASTRAOS, ONEUI,").twin("    const val ID_LINEAGE = ", ("ID_LINEAGE", "ID_ASTRAOS"), ("lineage24-infiniti", ID)).sub(" LINEAGE24, ONEUI95,", " LINEAGE24, ASTRAOS, ONEUI95,")
    i.sub("    val ONEUI95 = ImageRef(\n", f'''    /** astraOS Mobile: plain Android 17 with SysBoard (https://github.com/tnuproject/astraos). */
    val ASTRAOS = LINEAGE24.copy(id = ID_ASTRAOS, label = {q(f"astraOS {ver}")}, shortName = "astraOS", name = {q(f"astraOS {ver}")}, blurb = "astraOS for phones.", downloadUrl = "https://github.com/tnuproject/astraos", buildId = {q(rom.get("build_id", ""))},
        gzName = {q(os.path.basename(gz))}, gzBytes = {os.path.getsize(gz)}L, gzSha256 = "{sha(gz)}", rawBytes = {os.path.getsize(img)}L, rawSha256 = "{sha(img)}", testedOn = null, googleServices = false, family = SystemFamily.ASTRAOS)

    val ONEUI95 = ImageRef(\n''').save()
    prof = BASE["phones"].get(dev) or sys.exit(f"OneOS has no profile for {dev}"); p = Text(top, CORE + "Profiles.kt"); p.twin("    private val LINEAGE_CHOICE = ", ("LINEAGE", "ASTRAOS")); a = p.t.index(f"val {re.search(r'const val (ID_[A-Z0-9_]+) = ' + json.dumps(prof), p.t)[1][3:]} = "); b = p.t.index("LINEAGE_CHOICE,", a)
    if b - a > 900: sys.exit("Profiles.kt: the choices of this phone are not where they were")
    p.t = p.t[:b] + "ASTRAOS_CHOICE, " + p.t[b:]; p.save()
    # ---- what the app calls it, and its picture
    Text(top, CORE + "ArtworkFraming.kt").twin("SystemFamily.LINEAGE ->", ("LINEAGE", "ASTRAOS")).save(); o = Text(top, UI + "OsArtworkView.kt"); o.twin("LINEAGE", ("LINEAGE", "ASTRAOS"), ("os_lineage", "os_astraos"), n=3).save()
    y = Text(top, UI + "SystemsActivity.kt"); y.twin("val lineage = ", ("lineage", "astra"), ("LINEAGE24", "ASTRAOS"), ("LINEAGE", "ASTRAOS")).twin("CatalogEntry(lineage.name", ("lineage", "astra"), ("os_astra,", "os_astraos,")).save()
    Text(top, "app-android/app/src/main/res/values/strings_model.xml").twin("image_desc_lineage24_infiniti", ("lineage24_infiniti", ID)).sub(rf'(<string name="image_desc_{ID}">)[^<]*', r"\1astraOS for phones (Android 17), with SysBoard. Under construction.", rx=True).save()
    g = Text(top, ROOT + "StageStatus.kt"); g.sub("    LINEAGEOS,\n", "    LINEAGEOS,\n\n    /** SysBoard's package, it.astraos.sysboard. */\n    ASTRAOS,\n").twin("            MOTOROLA -> SystemFamily.MOTOROLA", ("MOTOROLA", "ASTRAOS")).sub("guest == GuestData.MOTOROLA ->", "guest == GuestData.MOTOROLA || guest == GuestData.ASTRAOS ->").sub('                guestLines.any { it == "packages $EVOX_WORD" } -> GuestData.PIXEL\n', '                guestLines.any { it == "packages $ASTRAOS_WORD" } -> GuestData.ASTRAOS\n                guestLines.any { it == "packages $EVOX_WORD" } -> GuestData.PIXEL\n').twin('const val MOTOROLA_WORD = ', ("MOTOROLA", "ASTRAOS"), ("com.motorola.", "it.astraos.sysboard")).save()
    for f, d in (("os_lineage", "drawable-nodpi"), ("os_lineage_header", "drawable-nodpi")):
        to = os.path.join(top, "app-android/app/src/full/res", d, f.replace("lineage", "astraos") + ".png"); open(to, "wb").write(open(f"{H}/{f.replace('os_lineage', 'card')}.png", "rb").read())
    # ---- Astraify brings the image over the cable into the app's own folder: then nothing is left to pick
    Text(top, UI + "EditionHome.kt").sub("    fun created(a: MainActivity) {\n", """    /** astraOS: what Astraify brought over the cable is the picked file, once for each time that it brings one. */
    private fun brought(a: Context) = runCatching {
        val f = java.io.File(a.getExternalFilesDir(null) ?: return@runCatching, "astraos.img.gz"); val p = SessionPrefs.p(a); val at = f.lastModified()
        if (!f.isFile || f.length() != Images.ASTRAOS.gzBytes || p.getLong("astraos_at", 0) == at) return@runCatching
        SessionPrefs.setPicked(a, android.net.Uri.fromFile(f), Images.ASTRAOS.gzName, f.length()); SessionPrefs.setSource(a, SessionPrefs.Source.GZ); p.edit().putLong("astraos_at", at).apply()
    }

    fun created(a: MainActivity) {
        brought(a)
""").save()
    # ---- root's side: what may be staged, and for which phone
    root.sub('host_installd.txt"\nSET_COMMON=', f'host_installd.txt {" ".join(more)}"\nSET_COMMON='); root.sub('\nSET_LINEAGE="', f'\nSET_ASTRAOS="{" ".join(names)}"\nSET_LINEAGE="'); root.sub('        lineage) echo "$SET_LINEAGE ', f'        {SET}) echo "$SET_ASTRAOS" ;;\n        lineage) echo "$SET_LINEAGE ')
    root.twin("        lineage) echo lineage24-infiniti ;;", ("lineage24-infiniti", ID), ("lineage", SET)).twin("        lineage24-infiniti) echo lineage ;;", ("lineage24-infiniti", ID), ("lineage", SET)).twin(f'"{prof} lineage24-infiniti") echo lineage ;;', ("lineage24-infiniti", ID), ("lineage", SET))
    root.sub('        lineage24-infiniti) echo "', f'        {ID}) echo "{os.path.getsize(img)} {sha(img)}" ;;\n        lineage24-infiniti) echo "').sub('    if grep -q -s -F "org.evolution.updater" "$pk"; then\n', f'    if grep -q -s -F "it.astraos.sysboard" "$pk"; then\n        echo {SET}\n    elif grep -q -s -F "org.evolution.updater" "$pk"; then\n').save()
    Text(top, "app-android/app/src/full/assets/root/status.list").sub("for w in com.oplus. ", "for w in it.astraos.sysboard com.oplus. ").save()
    Text(top, ROOT + "RootScript.kt").sub('"host_installd.txt",\n    )', '"host_installd.txt", ' + ", ".join(f'"{n}"' for n in more) + ",\n    )").save()
    b = Text(top, "app-android/app/build.gradle.kts"); b.sub('    // One UI 9.5 (0.5.22, untested): the Galaxy S26 Ultra build', f'    "{SET}" to (File(repoRoot, "{src}") to listOf("tethering_payload.img", "cellbroadcast_payload.img")),\n    // One UI 9.5 (0.5.22, untested): the Galaxy S26 Ultra build').sub('    "host_installd.txt" to File(repoRoot, "switcher/patches/host_installd.txt"),\n', '    "host_installd.txt" to File(repoRoot, "switcher/patches/host_installd.txt"),\n' + "".join(f'    "{n}" to File(repoRoot, "switcher/assets/{n}"),\n' for n in more)).save()
    print(f"astraOS {ver} for {dev} ({prof}): {len(names)} files, {size >> 20} MB")

def card(app, gz, rom, dev, to):
    """The card that Astraify reads (crates/bridge/src/shelf.rs): what this version is made of."""
    import datetime; r = json.load(open(rom)); part = lambda p: {"file": os.path.basename(p), "size": os.path.getsize(p), "sha256": sha(p)}
    j = {"version": r["version"], "released": datetime.date.today().isoformat(), "notes": "", "way": "oneos", "phones": [dev], "sdk": BASE["sdk"], "app": part(app), "image": part(gz), "raw": r["size"]}
    open(to, "w").write(json.dumps(j, indent=2) + "\n"); print(json.dumps(j))

if __name__ == "__main__":
    c, a = sys.argv[1] if len(sys.argv) > 1 else "", sys.argv[2:]
    if c == "vold" and len(a) == 2: (newer(a[0]), vold(*a))
    elif c == "sets" and len(a) == 6: sets(*a)
    elif c == "card" and len(a) == 5: card(*a)
    else: sys.exit(__doc__)
