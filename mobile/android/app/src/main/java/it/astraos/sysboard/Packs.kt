package it.astraos.sysboard

import android.Manifest.permission as May
import android.app.Activity
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.content.pm.PackageInstaller
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Bundle
import android.os.Handler
import android.os.HandlerThread
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/** Apps of astraOS for phones (.apkg) that somebody opens: who made them is looked at first, then Android gets what is inside. */
class Packs(private val sh: Shell) {
    private val slow = HandlerThread("packs").apply { start() }.let { Handler(it.looper) }
    private val room = File(sh.filesDir, "packs"); private val apk = File(room, "app.apk")
    private var now = JSONObject(); private var app = ""; private var key = ""

    private fun show() = sh.tell("sys", JSONObject().put("pack", now).toString())
    fun open(u: Uri) = slow.post {
        now = JSONObject(); app = ""
        runCatching {
            room.mkdirs(); val f = File(room, "new.apkg"); sh.contentResolver.openInputStream(u)!!.use { i -> f.outputStream().use { i.copyTo(it) } }
            if (f.inputStream().use { it.read() == 0x50 && it.read() == 0x4b }) { apk.delete(); f.renameTo(apk); key = ""; now = plain() } else { now = JSONObject(Rom.pack(f.path, apk.path)); f.delete(); key = now.optString("key") }
            if (now.optString("wrong").isEmpty()) now.put("wrong", look())
        }.onFailure { Log.w(Shell.TAG, "app: $it"); now.put("wrong", "This app is damaged.") }
        if (now.optString("name").isEmpty()) now.put("name", u.lastPathSegment?.substringAfterLast('/') ?: ""); show(); sh.tell("pack", "null")
    }
    /** Not an app of astraOS but one as Android has them: who made it nobody has looked at, and that is said. */
    private fun plain(): JSONObject { val pm = sh.packageManager; val i = pm.getPackageArchiveInfo(apk.path, PackageManager.PackageInfoFlags.of(0)) ?: return JSONObject().put("wrong", "This app is damaged."); val a = i.applicationInfo!!; a.sourceDir = apk.path; a.publicSourceDir = apk.path
        return JSONObject().put("name", a.loadLabel(pm).toString().filter { !it.isISOControl() }.take(60)).put("version", i.versionName ?: "").put("about", "This app does not come from Market: nobody has looked at it. Install it only if you trust where you got it.") }
    /** What Android says of the app in it. Nothing, or why it cannot be put on the phone. */
    private fun look(): String {
        val pm = sh.packageManager; val i = pm.getPackageArchiveInfo(apk.path, PackageManager.PackageInfoFlags.of((PackageManager.GET_PERMISSIONS or PackageManager.GET_SIGNING_CERTIFICATES).toLong())) ?: return "This app is damaged."; app = i.packageName
        i.applicationInfo?.let { a -> a.sourceDir = apk.path; a.publicSourceDir = apk.path; runCatching { sh.picture("pack", sh.apps.face(a.loadIcon(pm))) } }
        val there = runCatching { pm.getPackageInfo(app, PackageManager.PackageInfoFlags.of(0)) }.getOrNull(); val old = if (key.isEmpty()) null else sh.store().getString("pack ${now.optString("id")}", null)?.split("\n")
        // (an app of the system takes a newer one of the same maker, as the Market brings it; SysBoard and what belongs to it come with the system only)
        val same = app.startsWith("it.astraos.") && app != "it.astraos.beside" && there != null && pm.hasSigningCertificate(app, signer(i) ?: ByteArray(0), PackageManager.CERT_INPUT_SHA256)
        if (app == sh.packageName || !same && there != null && (there.applicationInfo?.flags ?: 0) and ApplicationInfo.FLAG_SYSTEM != 0) return "This app uses the name of a system app and will not be opened."
        if (old != null && old[0] != key && installed(old.getOrElse(1) { "" })) return "An app with this name from another developer is already installed. Remove it first."
        if (there != null) now.put("had", there.versionName ?: ""); now.put("allow", JSONArray(i.requestedPermissions.orEmpty().mapNotNull { asks[it] }.distinct())); return ""
    }
    private fun signer(i: android.content.pm.PackageInfo): ByteArray? = i.signingInfo?.apkContentsSigners?.singleOrNull()?.let { java.security.MessageDigest.getInstance("SHA-256").digest(it.toByteArray()) }
    private fun installed(p: String) = runCatching { sh.packageManager.getPackageInfo(p, PackageManager.PackageInfoFlags.of(0)) }.isSuccess
    private val asks = mapOf(May.INTERNET to "network", May.READ_MEDIA_IMAGES to "photos", May.READ_MEDIA_VIDEO to "photos", May.READ_EXTERNAL_STORAGE to "files", May.MANAGE_EXTERNAL_STORAGE to "files", May.RECORD_AUDIO to "microphone", May.CAMERA to "camera", May.ACCESS_FINE_LOCATION to "place", May.ACCESS_COARSE_LOCATION to "place",
        May.READ_CONTACTS to "people", May.READ_CALENDAR to "days", May.READ_SMS to "words", May.SEND_SMS to "words", May.RECEIVE_SMS to "words", May.CALL_PHONE to "calls", May.READ_CALL_LOG to "calls", May.BLUETOOTH_CONNECT to "near", May.BLUETOOTH_SCAN to "near", May.POST_NOTIFICATIONS to "notes")

    fun act(what: String) { if (what == "add") slow.post(::add) else slow.post { apk.delete() } }
    private fun add() { runCatching {
        val pi = sh.packageManager.packageInstaller; val id = pi.createSession(PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL).apply { setAppPackageName(app); setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED); setInstallReason(PackageManager.INSTALL_REASON_USER); setSize(apk.length()) })
        pi.openSession(id).use { s -> s.openWrite("app", 0, apk.length()).use { o -> apk.inputStream().use { it.copyTo(o) }; s.fsync(o) }; s.commit(PendingIntent.getBroadcast(sh, id, Intent(sh, Packed::class.java), PendingIntent.FLAG_MUTABLE or PendingIntent.FLAG_UPDATE_CURRENT).intentSender) }
    }.onFailure { failed(it.toString()) } }
    fun failed(why: String) { Log.w(Shell.TAG, "app: $why"); slow.post { now.put("state", "").put("wrong", "The app could not be installed."); show(); apk.delete() } }
    fun done() { slow.post {
        if (key.isNotEmpty()) sh.store().edit().putString("pack ${now.optString("id")}", "$key\n$app").apply(); apk.delete()
        // (the home screen hears of it by itself, a moment later: only then it can be opened)
        for (n in 0..60) { val id = sh.apps.idOf(app); if (id != null) { now.put("id", id); break }; Thread.sleep(50) }; now.put("state", "done"); show()
    } }
}

/** What Android says when an app was put there, or was not. */
class Packed : BroadcastReceiver() {
    override fun onReceive(c: Context, i: Intent) { val s = i.getIntExtra(PackageInstaller.EXTRA_STATUS, -1); val p = Shell.now?.packs ?: return; if (s == PackageInstaller.STATUS_SUCCESS) p.done() else p.failed("$s ${i.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE)}") }
}
/** Somebody opens an .apkg: the sheet comes over what is there. */
class Unpack : Activity() {
    override fun onCreate(b: Bundle?) { super.onCreate(b); intent.data?.let { Shell.now?.packs?.open(it) }; finish() }
}
