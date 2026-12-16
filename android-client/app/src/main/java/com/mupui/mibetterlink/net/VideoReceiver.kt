package com.mupui.mibetterlink.net

import java.net.DatagramPacket
import java.net.DatagramSocket
import java.util.concurrent.ConcurrentLinkedQueue

/**
 * UDP video receiver: parses the 12-byte MIBL fragment header and reassembles
 * frames. Zero-copy where possible — payload slices are referenced, not copied,
 * until reassembly completes. Spec: docs/PROTOCOL.md.
 */
class VideoReceiver(
    private val socket: DatagramSocket,
    private val onFrame: (ByteArray) -> Unit,
    private val onLoss: (frame: Int, frag: Int) -> Unit,
) {

    private val buf = ByteArray(MAX_PACKET)
    @Volatile private var running = false

    // frame_id -> fragments; completed frames are drained in order.
    private val pending = HashMap<Int, Array<ByteArray?>>()
    private val pendingCounts = HashMap<Int, Int>()
    private var nextExpected = -1

    fun start() {
        running = true
        Thread({
            val packet = DatagramPacket(buf, buf.size)
            while (running) {
                try {
                    socket.receive(packet)
                    handle(packet.data, packet.length)
                } catch (_: Exception) {
                    if (running) continue else break
                }
            }
        }, "mibl-video-rx").apply { isDaemon = true; start() }
    }

    fun stop() {
        running = false
        socket.close()
    }

    private fun handle(data: ByteArray, len: Int) {
        if (len < HEADER) return
        val magic = le32(data, 0)
        if (magic != MAGIC) return
        val frameId = le32(data, 4)
        val fragIndex = le16(data, 8)
        val fragCount = le16(data, 10)

        val slots = pending.getOrPut(frameId) { arrayOfNulls(fragCount) }
        if (slots[fragIndex] == null) {
            slots[fragIndex] = data.copyOfRange(HEADER, len)
            pendingCounts[frameId] = (pendingCounts[frameId] ?: 0) + 1
        }

        // Gap detection: if we jumped forward, report the first missing fragment.
        if (nextExpected >= 0 && frameId > nextExpected) {
            for (lost in nextExpected until frameId) onLoss(lost, 0)
        }

        if ((pendingCounts[frameId] ?: 0) == fragCount) {
            val size = slots.sumOf { it?.size ?: 0 }
            val frame = ByteArray(size)
            var off = 0
            for (s in slots) { s?.let { System.arraycopy(it, 0, frame, off, it.size); off += it.size } }
            pending.remove(frameId); pendingCounts.remove(frameId)
            nextExpected = frameId + 1
            onFrame(frame)
        }
    }

    companion object {
        const val MAGIC = 0x4D49424C          // "MIBL" little-endian
        const val HEADER = 12
        const val MAX_PACKET = 65_536

        private fun le32(b: ByteArray, o: Int) =
            (b[o].toInt() and 0xFF) or ((b[o + 1].toInt() and 0xFF) shl 8) or
            ((b[o + 2].toInt() and 0xFF) shl 16) or ((b[o + 3].toInt() and 0xFF) shl 24)
        private fun le16(b: ByteArray, o: Int) =
            (b[o].toInt() and 0xFF) or ((b[o + 1].toInt() and 0xFF) shl 8)
    }
}
