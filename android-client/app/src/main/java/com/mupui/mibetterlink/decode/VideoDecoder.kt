package com.mupui.mibetterlink.decode

import android.media.MediaCodec
import android.media.MediaFormat
import android.view.Surface
import java.util.concurrent.LinkedBlockingQueue

/**
 * Hardware decoder: feeds H.264/H.265 NAL frames from [VideoReceiver] into
 * MediaCodec and renders straight onto a Surface (Watch mode surface today,
 * the VR compositor surface in v0.3).
 */
class VideoDecoder(
    private val surface: Surface,
    private val codec: String,
) {
    private val mime = if (codec == "hevc") MediaFormat.MIMETYPE_VIDEO_HEVC
                       else MediaFormat.MIMETYPE_VIDEO_AVC

    private val decoder: MediaCodec = MediaCodec.createDecoderByType(mime)
    private val queue = LinkedBlockingQueue<ByteArray>(MAX_QUEUE)
    @Volatile private var running = false

    fun start(width: Int, height: Int) {
        val format = MediaFormat.createVideoFormat(mime, width, height).apply {
            setInteger(MediaFormat.KEY_MAX_INPUT_SIZE, MAX_INPUT)
            // Annex-B start codes arrive from the PC encoder; no csd needed for
            // in-band SPS/PPS. Interlacing is never used.
            setInteger(MediaFormat.KEY_LOW_LATENCY, 1)
        }
        decoder.configure(format, surface, null, 0)
        decoder.start()
        running = true
        Thread(this::drainLoop, "mibl-decode").apply { isDaemon = true; start() }
    }

    fun submit(frame: ByteArray): Boolean = queue.offer(frame)

    fun stop() {
        running = false
        decoder.stop()
        decoder.release()
        queue.clear()
    }

    private fun drainLoop() {
        val info = MediaCodec.BufferInfo()
        while (running) {
            // Input: offer any queued frame.
            val frame = queue.poll()
            if (frame != null) {
                val idx = try { decoder.dequeueInputBuffer(10_000) } catch (_: Exception) { -1 }
                if (idx >= 0) {
                    val inBuf = decoder.getInputBuffer(idx)
                    if (inBuf != null && frame.size <= inBuf.capacity()) {
                        inBuf.clear(); inBuf.put(frame)
                        decoder.queueInputBuffer(idx, 0, frame.size, pts(), 0)
                    } else {
                        decoder.queueInputBuffer(idx, 0, 0, pts(), 0)
                    }
                }
            }
            // Output: release every decoded frame to the surface immediately.
            while (true) {
                val outIdx = try { decoder.dequeueOutputBuffer(info, 0) } catch (_: Exception) { -1 }
                if (outIdx < 0) break
                decoder.releaseOutputBuffer(outIdx, true)
            }
        }
    }

    private fun pts(): Long = System.nanoTime() / 1_000

    companion object {
        const val MAX_QUEUE = 8          // ~90ms at 90fps — never buffer more
        const val MAX_INPUT = 1 shl 20   // 1 MiB frame ceiling
    }
}
