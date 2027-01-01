package it.astraos.sysboard

import android.app.Service
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.net.Uri
import android.os.Handler
import android.os.HandlerThread
import android.os.IBinder
import android.os.Message
import android.os.Messenger
import android.provider.MediaStore
import android.util.Log
import java.nio.ByteBuffer
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** A picture of the screen: Android asks for it here (power and quieter at once, or another part of the system). It is seen at
 *  once, small in the corner (shot.rs), and lies in Photos a moment later. */
class Shot : Service() {
    companion object {
        private val slow by lazy { HandlerThread("shot").apply { start() }.let { Handler(it.looper) } }
        @Volatile private var last: Uri? = null; @Volatile private var kind = "image/png"
        /** A film of the screen is ready: it lies in the corner as a picture does. */
        fun gave(sh: Shell, u: Uri, mime: String, b: Bitmap?) { last = u; kind = mime; if (b != null) { sh.picture("shot", b); sh.tell("shot", "null") } }
        fun take(sh: Shell, then: (Uri?) -> Unit = {}) = slow.post { val u = runCatching { shoot(sh) }.onFailure { Log.w(Shell.TAG, "screen: $it") }.getOrNull(); then(u) }
        /** The window manager gives it to the part of the system that may read the screen. (Its name for it has changed more than once, its way has not.) */
        private fun look(): Bitmap = runCatching { seen() }.getOrElse { Log.w(Shell.TAG, "screen, by the windows: ${(it as? java.lang.reflect.InvocationTargetException)?.targetException ?: it}"); told() }
        private fun seen(): Bitmap { val g = Class.forName("android.view.WindowManagerGlobal").getMethod("getWindowManagerService").invoke(null); val m = Class.forName("android.view.IWindowManager").methods.first { it.name == "captureDisplay" && it.parameterCount == 3 }; val (_, args, ear) = m.parameterTypes; val of = ear.declaringClass ?: throw Exception("no place for ${ear.name}")
            val b = Class.forName(args.name + "\$Builder"); val a = b.getMethod("build").invoke(b.getDeclaredConstructor().apply { isAccessible = true }.newInstance()); val l = of.getMethod("createSyncCaptureListener").invoke(null); m.invoke(g, android.view.Display.DEFAULT_DISPLAY, a, l)
            val h = Class.forName(of.name + "\$SynchronousScreenCaptureListener").getMethod("getBuffer").apply { isAccessible = true }.invoke(l) ?: throw Exception("nothing came"); val p = h.javaClass.getMethod("asBitmap").invoke(h) as Bitmap; return p.copy(Bitmap.Config.ARGB_8888, false) }
        /** (What is on the screen, dot by dot: four numbers, then the dots.) */
        private fun told(): Bitmap { val p = ProcessBuilder("/system/bin/screencap").redirectError(java.io.File("/dev/null")).start(); val b = p.inputStream.use { it.readBytes() }; p.waitFor(); if (b.size < 16) throw Exception("nothing seen (${p.exitValue()})"); val d = ByteBuffer.wrap(b).order(java.nio.ByteOrder.nativeOrder()); val w = d.getInt(); val h = d.getInt(); d.getInt(); d.position(b.size - w * h * 4)
            return Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888).apply { copyPixelsFromBuffer(d) } }
        private fun shoot(sh: Shell): Uri? {
            val b = look(); last = null; kind = "image/png"; val k = 540f / b.width; sh.main.post { Sounds.play(sh, "shot") }; sh.picture("shot", Bitmap.createScaledBitmap(b, 540, (b.height * k).toInt(), true)); sh.tell("shot", "null")
            val r = sh.contentResolver; val n = Rom.word("Screenshot") + SimpleDateFormat(" yyyy-MM-dd HH.mm.ss", Locale.ROOT).format(Date()) + ".png"
            val u = r.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, ContentValues().apply { put(MediaStore.Images.Media.DISPLAY_NAME, n); put(MediaStore.Images.Media.MIME_TYPE, "image/png"); put(MediaStore.Images.Media.RELATIVE_PATH, "Pictures/Screenshots"); put(MediaStore.Images.Media.IS_PENDING, 1) }) ?: return null
            r.openOutputStream(u)!!.use { b.compress(Bitmap.CompressFormat.PNG, 100, it) }; r.update(u, ContentValues().apply { put(MediaStore.Images.Media.IS_PENDING, 0) }, null, null); last = u; return u
        }
        /** The small picture was tapped, or pulled up. (It may still be on its way to Photos.) */
        fun act(sh: Shell, what: String) = slow.post { val u = last ?: return@post; val i = Intent(if (what == "share") Intent.ACTION_SEND else Intent.ACTION_VIEW).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK); if (what == "share") i.setType(kind).putExtra(Intent.EXTRA_STREAM, u) else i.setDataAndType(u, kind).setPackage(if (kind == "image/png") "it.astraos.photos" else "it.astraos.videos")
            sh.main.post { runCatching { sh.startActivity(if (what == "share") Intent.createChooser(i, null).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK) else i) }.onFailure { Log.w(Shell.TAG, "picture: $it") } } }
    }
    override fun onBind(i: Intent?): IBinder = Messenger(object : Handler(slow.looper) { override fun handleMessage(m: Message) { val to = m.replyTo; val s = Shell.now ?: return; if (!Chord.shoots()) { runCatching { to?.send(Message.obtain(null, 2)) }; return }; take(s) { u -> runCatching { to?.send(Message.obtain(null, 1, u)); to?.send(Message.obtain(null, 2)) } } } }).binder
}
