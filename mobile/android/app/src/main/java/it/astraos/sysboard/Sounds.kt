package it.astraos.sysboard

import android.content.Context
import android.media.*
import android.provider.Settings
import java.io.File

/** The small sounds of the system: those of the computer, as files in the image (mobile/rom/sounds.rs). They are quiet when the
 *  phone is, and when sounds on touch are off. */
object Sounds {
    private const val AT = "/product/media/audio/ui/astra_"
    private val pool by lazy { SoundPool.Builder().setMaxStreams(4).setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ASSISTANCE_SONIFICATION).setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION).build()).build().apply { setOnLoadCompleteListener { p, id, bad -> if (bad == 0 && id == wants) { wants = 0; p.play(id, 1f, 1f, 1, 0, 1f) } } } }
    private val had = HashMap<String, Int>(); private var wants = 0
    fun play(c: Context, name: String) {
        if (Settings.System.getInt(c.contentResolver, Settings.System.SOUND_EFFECTS_ENABLED, 1) == 0) return
        val id = had[name]; if (id != null) { pool.play(id, 1f, 1f, 1, 0, 1f); return }
        val f = File("$AT$name.ogg"); if (f.exists()) { wants = pool.load(f.path, 1); had[name] = wants }
    }
}
