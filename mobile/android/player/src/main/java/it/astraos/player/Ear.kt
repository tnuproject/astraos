package it.astraos.player

import android.annotation.SuppressLint
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder
import android.util.Log
import java.io.RandomAccessFile
import java.nio.ByteBuffer
import java.nio.ByteOrder

/** Writes down what the microphone hears: a plain file of sound, as on the computer. */
class Ear(private val path: String) : Thread("hears") {
    @Volatile var still = false; @Volatile private var over = false
    init { Stay.want("ear", true) }
    fun end() { over = true; Stay.want("ear", false) }
    @SuppressLint("MissingPermission")
    override fun run() {
        val rate = 48000; val room = maxOf(AudioRecord.getMinBufferSize(rate, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT), 9600); var r: AudioRecord? = null
        try { RandomAccessFile(path, "rw").use { f ->
            f.setLength(0); f.write(head(rate, 0)); r = AudioRecord(MediaRecorder.AudioSource.MIC, rate, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT, room * 2); val a = r!!; a.startRecording(); val b = ByteArray(9600); var n = 0; var said = 0
            while (!over) { val k = a.read(b, 0, b.size); if (k <= 0) break; if (still) continue; f.write(b, 0, k); n += k; if (n - said > 48000) { said = n; f.seek(0); f.write(head(rate, n)); f.seek(f.length()) } }; f.seek(0); f.write(head(rate, n))
        } } catch (e: Exception) { Log.w("Lyra", "recording: $e") } finally { r?.let { runCatching { it.stop() }; it.release() } }
    }
    private fun head(rate: Int, n: Int): ByteArray = ByteBuffer.allocate(44).order(ByteOrder.LITTLE_ENDIAN).put("RIFF".toByteArray()).putInt(36 + n).put("WAVEfmt ".toByteArray()).putInt(16).putShort(1).putShort(1).putInt(rate).putInt(rate * 2).putShort(2).putShort(16).put("data".toByteArray()).putInt(n).array()
}
