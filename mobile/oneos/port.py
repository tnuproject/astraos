#!/usr/bin/env python3
"""astraOS as one more system in OneOS: port.py [vold|inside|sets|only|card] ONEOS ...

OneOS (https://github.com/fahadalijaved/OneOS, Apache-2.0) starts a second Android on a Galaxy, beside One UI and on its
kernel and drivers. Nothing of it is kept here: get.sh fetches it as it was published, and this puts in what is astraOS's:
its image, the set of patched files that OneOS's own scripts make from that image, and the drivers of the phone.
Parts of its session scripts come from OneLineage (Apache-2.0 as well since 2026-11-15). What is built with this carries
the texts of both licences and their notices, and says what was changed (README.md).

  port.py vold  ONEOS SYSTEM.IMG            before scripts/make-overlays.sh: our build of vold, and what this Android has different
  port.py inside ONEOS                      before OneOS's part for the other system is built: what of it is astraOS's
  port.py sets  ONEOS SYSTEM.IMG GZ ROM.JSON OEM_DIR OVERLAYS     after it: everything else
  port.py only  ONEOS DEVICE                       after "sets": this one system and this one phone, and nothing else
  port.py card  APP.APK ROM.JSON DEVICE TO         build.json, for Astraify (the image is in the app)
"""
import glob, hashlib, json, os, re, shutil, subprocess, sys, tarfile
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

def wires(top):
    """How sockets are marked for a network changed in QPR2 as well (FwmarkClient::send(fd, CmdId, ...)), and netd is One UI's, which
    reads the older way: every socket was refused with EBADMSG, so Wi-Fi was let go of a tenth of a second after it had its address
    and nothing went through mobile data. OneOS binds One UI's own library over the image's for previews; our system needs it too."""
    Text(top, "switcher/assets/guest_prepare.sh").sub('if [ -n "$PV_CODE" ] && [ "$PV_CODE" != REL ] && [ "${ONEOS_GUEST_HOST_NETD_CLIENT:-1}" = 1 ]; then\n',
        'if { { [ -n "$PV_CODE" ] && [ "$PV_CODE" != REL ]; } || grep -q "^ro.astraos.version=" "$ROOTFS/system/build.prop" 2>/dev/null; } && [ "${ONEOS_GUEST_HOST_NETD_CLIENT:-1}" = 1 ]; then\n').sub(
        """            echo "Preview image: One UI's $lib/libnetd_client.so (its netd's fwmark protocol)\"""", """            echo "One UI's $lib/libnetd_client.so is bound over the image's (its netd's fwmark protocol)\"""").save()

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
    # (it compiles the programs of the screen a minute after the first start, and ends them, so that they begin anew with that: ours is nearly all machine code already, and would go away under the finger)
    Text(top, "switcher/assets/guest_prepare.sh").sub('                      for p in $ime $home com.android.systemui; do\n', '                      for p in $ime $home com.android.systemui; do\n                          [ "$home" = it.astraos.sysboard ] && break\n').save()
    Text(top, "switcher/assets/guest_props.sh").sub('        for f in $ROOTPARTS; do\n            [ -f "$f" ]', '        [ -f "$STAGE/astraos_oem.sh" ] && { ASTRA=props; . "$STAGE/astraos_oem.sh"; }\n        for f in $ROOTPARTS; do\n            [ -f "$f" ]').save()
    # ---- the words on the screen while one system goes and the other comes (they know a system by how its image is called; who is not in the list is "ColorOS 17")
    Text(top, "switcher/assets/boot_status.sh").sub("lineage*) oneos_boot_name='LineageOS 24';;", "lineage*) oneos_boot_name='LineageOS 24';; astraos*) oneos_boot_name='astraOS';;").save()
    more = ["astraos_oem.sh", "astraos_oem.tar"]
    # (and those of all phones, to choose from: astra_chosen there)
    if os.path.exists("rom/drivers.tar"): shutil.copy("rom/drivers.tar", f"{A}/astraos_drivers.tar"); more.append("astraos_drivers.tar")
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

def named(top, module):
    """Names and pictures of one of its two apps."""
    for f in glob.glob(os.path.join(top, f"app-android/{module}/src/**/res/values*/strings*.xml"), recursive=True):
        if "/probe/" in f: continue
        t = open(f, encoding="utf-8").read(); n = "\n".join(l if re.search(r'name="(?:about_|contributors?_|credit)', l) else re.sub(r"(?:(?<=\\n)|\b)OneOS\b", "astraOS", l) for l in t.split("\n"))
        if n != t: open(f, "w", encoding="utf-8").write(n)
    d = {"app": "app-android/app/src/full/res/", "guest": "app-android/guest/src/main/res/"}[module]
    for old in ("drawable/ic_launcher_foreground.xml", "drawable/ic_launcher_background.xml"): p = os.path.join(top, d, old); os.path.exists(p) and os.remove(p)
    os.makedirs(os.path.join(top, d, "drawable-nodpi"), exist_ok=True); shutil.copy(f"{H}/logo.png", os.path.join(top, d, "drawable-nodpi/ic_launcher_foreground.png"))
    open(os.path.join(top, d, "drawable/ic_launcher_background.xml"), "w").write('<shape xmlns:android="http://schemas.android.com/apk/res/android"><solid android:color="#08080C" /></shape>\n')


def inside(top):
    """The part of it that runs in astraOS (built first: the sets take it along)."""
    G = "app-android/guest/src/main/"; named(top, "guest")
    # ---- in astraOS there is no app of it to be seen: Settings of astraOS leads to "Return to One UI", and root is not for apps
    m = Text(top, G + "AndroidManifest.xml"); m.sub("""            <intent-filter>
                <action android:name="android.intent.action.MAIN" />
                <category android:name="android.intent.category.LAUNCHER" />
            </intent-filter>
""", "").sub('        <activity android:name=".ModuleWebActivity" android:exported="false" />\n        <activity android:name=".GuestModulesActivity" android:exported="false" />\n', "")
    m.sub('<activity android:name=".ReturnSplashActivity" android:exported="false"', '<activity android:name=".ReturnSplashActivity" android:exported="true" android:permission="it.astraos.permission.OURS"')
    m.sub(r'            <intent-filter android:priority="100">\n(?:.*\n){3}', "", rx=True).save()

def card(app, rom, dev, to):
    """The card that Astraify reads (crates/bridge/src/shelf.rs): what this version is made of."""
    import datetime; r = json.load(open(rom)); part = lambda p: {"file": os.path.basename(p), "size": os.path.getsize(p), "sha256": sha(p)}
    j = {"version": r["version"], "released": datetime.date.today().isoformat(), "notes": "", "way": "oneos", "phones": [dev], "sdk": BASE["sdk"], "app": part(app), "image": {"file": "", "size": 0, "sha256": ""}, "raw": r["size"]}
    open(to, "w").write(json.dumps(j, indent=2) + "\n"); print(json.dumps(j))


def around(apk, to):
    """The app without the system in it (which is most of it, and often the same as last time): a line with where it was and its
    sum, then what is before and after it. `join` puts one that is already there back into its place, byte for byte."""
    at, n = place(apk); h = hashlib.sha256()
    with open(apk, "rb") as f, open(to, "wb") as o:
        a = f.read(at); left = n
        while left: b = f.read(min(left, 1 << 22)); h.update(b); left -= len(b)
        o.write(json.dumps({"at": at, "size": n, "image": h.hexdigest(), "sha256": sha(apk)}).encode() + b"\n" + a); shutil.copyfileobj(f, o)

def join(part, old, to):
    """What `around` made, and an app that has the same system in it."""
    with open(part, "rb") as p, open(old, "rb") as f, open(to, "wb") as o:
        j = json.loads(p.readline()); o.write(p.read(j["at"])); at, n = place(old); n == j["size"] or sys.exit("another system"); f.seek(at); h = hashlib.sha256()
        while n: b = f.read(min(n, 1 << 22)); h.update(b); o.write(b); n -= len(b)
        h.hexdigest() == j["image"] or sys.exit("another system"); shutil.copyfileobj(p, o)
    sha(to) == j["sha256"] or sys.exit("it did not come out the same"); print("the same, byte for byte:", j["sha256"])

def place(apk):
    import zipfile
    i = zipfile.ZipFile(apk).getinfo("assets/astraos.img.gz"); f = open(apk, "rb"); f.seek(i.header_offset); h = f.read(30); return i.header_offset + 30 + int.from_bytes(h[26:28], "little") + int.from_bytes(h[28:30], "little"), i.compress_size

def only(top, dev):
    """One system, for the phones of Samsung that take it: what is left of OneOS's app is the way into astraOS and back. Nobody is told anything of
    the phone, and nothing comes from OneOS's servers that was not looked at here. Who made it stays written in "About"."""
    A = "app-android/app/src/full/"; SES = "app-android/app/src/full/kotlin/com/fahadali/oneos/session/"
    prof = BASE["phones"].get(dev) or sys.exit(f"OneOS has no profile for {dev}")
        # Every phone of Samsung with One UI 9 that OneOS gives plain Android to (its LineageOS) gets astraOS, too: the same system and the
    # same set of files, and the drivers are chosen there. Folding ones and tablets have screens that SysBoard does not know yet.
    Text(top, CORE + "Profiles.kt").sub("aospOnA16: Boolean): List<PhoneProfile> = when {\n", f'aospOnA16: Boolean): List<PhoneProfile> = STABLE.filter {{ p -> p.id == "{prof}" || (p.form == FormFactor.BAR && p.enabled && p.choices.any {{ it.imageId == Images.ID_LINEAGE }}) }}.map {{ it.copy(choices = listOf(ASTRAOS_CHOICE.copy(tested = it.id == "{prof}"))) }}\n\n    private fun others(a17OnA16: Boolean, colorOsOnA16: Boolean, aospOnA16: Boolean): List<PhoneProfile> = when {{\n').save()
    # ---- the first page is the one with the one button; there is nothing to choose
    Text(top, UI + "EditionHome.kt").sub("        return Intent(a, LauncherActivity::class.java)\n", "        return null\n").save()
    y = Text(top, UI + "SystemsActivity.kt"); y.sub(r"        val entries = listOfNotNull\(\n(?:.*\n)*?        \)\n", "        val entries = listOf(CatalogEntry(Images.ASTRAOS.name, Images.ASTRAOS, R.drawable.os_astraos, available.any { it.id == Images.ID_ASTRAOS }))\n", rx=True)
    y.sub("            override fun getItemCount() = Int.MAX_VALUE\n", "            override fun getItemCount() = entries.size\n").sub("            val target = Int.MAX_VALUE / 2 - (Int.MAX_VALUE / 2 % entries.size) + selected\n", "            val target = 0\n").sub(".takeIf { it >= 0 } ?: 2\n", ".takeIf { it >= 0 } ?: 0\n").save()
    r = Text(top, SES + "SessionPrefs.kt"); r.sub(r"(    fun newLook\(ctx: Context\): Boolean = ).*", r"\1false", rx=True)
    # while this is tried: what Android says during a session stays on the phone (nobody is sent anything, see below), so that a fault can be read afterwards
    r.sub('getBoolean("full_logs", false)', 'getBoolean("full_logs", true)').save()
    # ---- no counting, no reports, no updates or fixes of OneOS: those are for its own systems
    Text(top, "app-android/app/src/main/kotlin/com/fahadali/oneos/report/UsageCheckIn.kt").sub('getBoolean("enabled", true)', 'getBoolean("enabled", false) && false').save()
    Text(top, "app-android/app/src/main/kotlin/com/fahadali/oneos/report/ReportSender.kt").sub('        get() = BuildConfig.REPORT_URL', '        get() = false && BuildConfig.REPORT_URL').save()
    Text(top, SES + "AppUpdater.kt").sub("    fun check(ctx: Context, force: Boolean = false) {\n", "    fun check(ctx: Context, force: Boolean = false) {\n        if (NONE) return\n").sub("    fun dir(ctx: Context): File = ", "    /** What is newer comes with astraOS. */\n    private val NONE = true\n\n    fun dir(ctx: Context): File = ").save()
    Text(top, SES + "HotfixStore.kt").sub('    fun isOptOut(ctx: Context): Boolean = runCatching { prefs(ctx).getBoolean("opt_out", false) }.getOrDefault(false)', "    fun isOptOut(ctx: Context): Boolean = true").sub("    fun refresh(ctx: Context, budgetMs: Long = 60_000L): String {\n", '    fun refresh(ctx: Context, budgetMs: Long = 60_000L): String {\n        if (isOptOut(ctx)) return ""\n').save()
    # fixes that others keep for other phones: their list is checked against all phones, and here is only one
    open(os.path.join(top, "app-android/packages/patch-sources.json"), "w").write('{ "schema": 1, "contributors": [] }\n')
    # ---- the terms of those whose work this is, and that it was changed (Apache-2.0, 4): in the app, as they wrote them
    D = os.path.join(top, A, "assets/licences"); os.makedirs(D, exist_ok=True)
    for a, b in (("LICENSE", "Apache-2.0.txt"), ("NOTICE", "OneOS-NOTICE.txt"), ("CREDITS.md", "OneOS-CREDITS.md")): shutil.copy(os.path.join(top, a), os.path.join(D, b))
    shutil.copy(f"{H}/ONELINEAGE-NOTICE.txt", os.path.join(D, "OneLineage-NOTICE.txt"))
    open(os.path.join(D, "CHANGES.txt"), "w", encoding="utf-8").write(f"astraOS beside One UI is OneOS {BASE['version']} ({BASE['repo']}, commit {BASE['commit']}), changed: it starts astraOS only,"
        " its name and pictures in the app are those of astraOS, it counts and reports nothing, and it takes no updates from OneOS. Neither OneOS nor OneLineage made these changes or answers for them.\n"
        "Every change, as a program that makes it: https://github.com/tnuproject/astraos/tree/mobile/mobile/oneos\n"
        "OneOS's session scripts started from OneLineage (https://github.com/WeWaffles/OneLineage), Apache-2.0 since its commit 6f5a68ca2e of 2026-11-15. OneOS's own notice was written before that.\n"
        "astraOS itself is GPL-3.0-or-later: https://github.com/tnuproject/astraos/tree/mobile (its parts: Settings > General > About > Licences)\n")
    # what this phone needs with plain Android (its sound over Bluetooth) is asked for by the name of the system
    for f in ("guest_prepare.sh", "oneos_switch.sh"): Text(top, "switcher/assets/" + f).sub('"image": "(pixel9proxl-komodo|pixelos17-onyx|lineage24-infiniti|', '"image": "(pixel9proxl-komodo|pixelos17-onyx|astraos27|lineage24-infiniti|').save()
    # the whole way of setting it up and starting it, tried on a pretended phone (AstraTest.kt)
    shutil.copy(f"{H}/AstraTest.kt", os.path.join(top, "app-android/core/root/src/test/kotlin/com/fahadali/oneos/core/root/AstraTest.kt"))
    v = Text(top, UI + "AdvancedActivity.kt")
    v.sub(r"        CardRows\.toggle\(sessions, getString\(R\.string\.usage_count_title\)(?:.*\n){3}", "", rx=True).sub(r"        // The technical screens, behind one entry\.\n(?:.*\n){2}", "", rx=True).save()
    # ---- the image is in the app itself (assets/astraos.img.gz, put there after the build): laid down where OneOS keeps what it
    # fetched, so that it goes away by itself once the system is set up
    Text(top, UI + "EditionHome.kt").sub("    fun created(a: MainActivity) {\n        brought(a)\n", """    @Volatile private var unpacking = false

    /** The system comes with the app: laid down once, in the background; [again] when it is to be set up once more. */
    fun unpack(a: android.app.Activity, again: Boolean = false) {
        val app = a.applicationContext; val gz = Images.ASTRAOS.gzBytes; val f = com.fahadali.oneos.session.ImageFetcher.file(app, Images.ASTRAOS)
        if (unpacking || f.length() == gz || (!again && SessionPrefs.p(app).getLong("astraos_unpacked", 0) == gz)) return
        val fd = runCatching { app.assets.openFd("astraos.img.gz") }.getOrNull() ?: return; unpacking = true
        Thread {
            runCatching {
                f.parentFile?.mkdirs(); val t = java.io.File(f.path + ".new"); fd.use { x -> x.createInputStream().use { i -> t.outputStream().use { o -> i.copyTo(o, 1 shl 20) } } }
                check(t.length() == gz && t.renameTo(f)) { "it is not whole" }; SessionPrefs.p(app).edit().putLong("astraos_unpacked", gz).apply()
                SessionPrefs.setPicked(app, android.net.Uri.fromFile(f), Images.ASTRAOS.gzName, gz); SessionPrefs.setSource(app, SessionPrefs.Source.GZ)
                a.runOnUiThread { if (!a.isFinishing && !a.isDestroyed) a.recreate() }
            }.onFailure { android.util.Log.w("astraOS", "the system could not be laid down", it) }
            unpacking = false
        }.start()
    }

    fun created(a: MainActivity) {
        brought(a); unpack(a)
""").save()
    Text(top, UI + "SystemsActivity.kt").sub("        super.onCreate(savedInstanceState)\n        ArtworkTransitions.prepare(this)\n        toolbarLayout.setAdaptive", "        super.onCreate(savedInstanceState)\n        EditionHome.unpack(this, true)\n        ArtworkTransitions.prepare(this)\n        toolbarLayout.setAdaptive").save()
    named(top, "app"); A2 = os.path.join(top, A)
    p = os.path.join(A2, "res/drawable-nodpi/oneos_boot_icon.webp"); os.remove(p); shutil.copy(f"{H}/logo.png", p[:-5] + ".png"); shutil.copy(f"{H}/logo.png", os.path.join(top, "switcher/assets/oneos_boot_icon.png"))
    # ---- without root there is no "su" in astraOS at all: a copy of the maker's side's is not laid in
    g = Text(top, "switcher/assets/guest_prepare.sh"); g.sub('        [ -f "$SU_SRC" ] && cp "$SU_SRC" "$ROOTFS/system/xbin/su" && chmod 755 "$ROOTFS/system/xbin/su"\n', '        echo "no root in astraOS: its owner puts it on from a computer (astra root on)"\n').save()


if __name__ == "__main__":
    c, a = sys.argv[1] if len(sys.argv) > 1 else "", sys.argv[2:]
    if c == "vold" and len(a) == 2: (newer(a[0]), wires(a[0]), vold(*a))
    elif c == "sets" and len(a) == 6: sets(*a)
    elif c == "inside" and len(a) == 1: inside(*a)
    elif c == "only" and len(a) == 2: only(*a)
    elif c == "card" and len(a) == 4: card(*a)
    elif c == "around" and len(a) == 2: around(*a)
    elif c == "join" and len(a) == 3: join(*a)
    else: sys.exit(__doc__)
