package it.astraos.player

/** What is written in Rust (mobile/player). All of it is called on the one thread that draws, but `listen`. */
object Engine {
    /** In the system of astraOS the engine is there once for all apps (`<uses-native-library>`); elsewhere every app has its own. */
    init { runCatching { System.loadLibrary("player.astra") }.onFailure { System.loadLibrary("player") } }
    external fun begin(assets: String, app: String, home: String, files: String, lang: String, way: String, dark: Boolean): String?
    /** Waits until the app has something to say. */
    external fun listen()
    external fun surface(s: android.view.Surface?)
    /** In dots: the screen, and what of it is covered at its four edges. */
    external fun size(w: Int, h: Int, scale: Float, left: Int, top: Int, right: Int, bottom: Int)
    external fun touch(kind: Int, x: Float, y: Float)
    external fun key(name: String, words: String)
    external fun back(): Boolean
    external fun tell(what: String, with: String)
    /** 1: more is to come, 2: words are written, 4: the app has ended; the rest times 8: in so many thousandths it wants to be asked again. */
    external fun frame(seconds: Float): Int
    external fun next(): String?
    external fun fault(): String?
    /** What was asked, or what has happened: JSON (Hands.kt). From any thread. */
    external fun answer(v: String)
    /** A texture for a film of this name, or its end; and that there is a new picture in it. */
    external fun film(name: String, on: Boolean): Int
    external fun shown(name: String, w: Int, h: Int, m: FloatArray): Boolean
    external fun word(s: String): String
    /** What a code says that is somewhere in a grey picture; empty if there is none. (on any thread) */
    external fun code(grey: ByteArray, w: Int, h: Int): String
    /** The same for a code of bars: which one, a blank, what it says. */
    external fun bars(grey: ByteArray, w: Int, h: Int): String
    /** Both, in a picture that lies here: "qr …" or "ean13 …"; empty if there is none. */
    fun reads(path: String): String {
        val o = android.graphics.BitmapFactory.Options().apply { inJustDecodeBounds = true }; android.graphics.BitmapFactory.decodeFile(path, o); var n = 1; while (maxOf(o.outWidth, o.outHeight) / n > 2400) n *= 2
        val b = android.graphics.BitmapFactory.decodeFile(path, android.graphics.BitmapFactory.Options().apply { inSampleSize = n }) ?: return ""; val (w, h) = b.width to b.height; val px = IntArray(w * h); b.getPixels(px, 0, w, 0, 0, w, h); b.recycle()
        val g = ByteArray(w * h) { val c = px[it]; val a = c ushr 24; val l = ((c shr 16 and 255) * 77 + (c shr 8 and 255) * 151 + (c and 255) * 28) shr 8; ((l * a + 255 * (255 - a)) / 255).toByte() }
        val s = code(g, w, h); return if (s.isNotEmpty()) "qr $s" else bars(g, w, h)
    }
    /** One of the small sounds, written to a file. Works also when no app runs. */
    external fun bell(name: String, to: String)
}
