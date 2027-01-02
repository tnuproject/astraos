package it.astraos.player

import android.annotation.SuppressLint
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaFormat
import android.media.MediaMuxer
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
    companion object {
        /** One of these files, made small to be sent: AAC in an .m4a, or Opus in an .ogg, as messengers want what was spoken. */
        fun press(from: String, to: String) {
            val ogg = to.endsWith(".ogg"); val kind = if (ogg) MediaFormat.MIMETYPE_AUDIO_OPUS else MediaFormat.MIMETYPE_AUDIO_AAC
            val rate = 48000; val e = MediaCodec.createEncoderByType(kind); val m = MediaMuxer("$to.part", if (ogg) MediaMuxer.OutputFormat.MUXER_OUTPUT_OGG else MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4); var track = -1
            try {
                e.configure(MediaFormat.createAudioFormat(kind, rate, 1).apply { if (!ogg) setInteger(MediaFormat.KEY_AAC_PROFILE, MediaCodecInfo.CodecProfileLevel.AACObjectLC); setInteger(MediaFormat.KEY_BIT_RATE, if (ogg) 32000 else 128000); setInteger(MediaFormat.KEY_MAX_INPUT_SIZE, 16384) }, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE); e.start()
                java.io.File(from).inputStream().buffered().use { f -> f.skip(44); var n = 0L; var fed = false; val b = ByteArray(8192); val i = MediaCodec.BufferInfo()
                    while (true) {
                        if (!fed) { val k = e.dequeueInputBuffer(10000); if (k >= 0) { val r = f.readNBytes(b, 0, b.size); val at = n * 1000000 / (rate * 2); if (r <= 0) { fed = true; e.queueInputBuffer(k, 0, 0, at, MediaCodec.BUFFER_FLAG_END_OF_STREAM) } else { e.getInputBuffer(k)!!.put(b, 0, r); e.queueInputBuffer(k, 0, r, at, 0); n += r } } }
                        val k = e.dequeueOutputBuffer(i, 10000); if (k == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) { track = m.addTrack(e.outputFormat); m.start() }; if (k < 0) continue
                        if (i.size > 0 && i.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG == 0) m.writeSampleData(track, e.getOutputBuffer(k)!!, i); e.releaseOutputBuffer(k, false); if (i.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM != 0) break
                    } }
                m.stop(); if (!java.io.File("$to.part").renameTo(java.io.File(to))) throw Exception("The file could not be written")
            } finally { runCatching { e.release() }; runCatching { m.release() }; java.io.File("$to.part").delete() }
        }
    }
}
