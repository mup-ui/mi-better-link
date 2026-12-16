package com.mupui.mibetterlink

import android.os.Bundle
import android.view.SurfaceHolder
import android.view.SurfaceView
import androidx.appcompat.app.AppCompatActivity
import com.mupui.mibetterlink.decode.VideoDecoder
import com.mupui.mibetterlink.net.ControlChannel
import com.mupui.mibetterlink.net.VideoReceiver
import java.net.DatagramSocket
import java.net.InetAddress

/**
 * Watch mode (works end-to-end in v0.1): PC desktop is captured + encoded by
 * the server, this activity receives UDP fragments, hardware-decodes and
 * shows the picture full-screen on the headset.
 */
class WatchActivity : AppCompatActivity() {

    private var control: ControlChannel? = null
    private var receiver: VideoReceiver? = null
    private var decoder: VideoDecoder? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val surface = SurfaceView(this)
        setContentView(surface)

        val host = intent.getStringExtra(EXTRA_HOST) ?: return
        surface.holder.addCallback(object : SurfaceHolder.Callback {
            override fun surfaceCreated(holder: SurfaceHolder) = begin(host, holder.surface)
            override fun surfaceChanged(h: SurfaceHolder, f: Int, w: Int, ht: Int) {}
            override fun surfaceDestroyed(h: SurfaceHolder) = teardown()
        })
    }

    private fun begin(host: String, surface: android.view.Surface) {
        val ch = ControlChannel { /* status toasts land with the v0.2 UI */ }
        control = ch
        ch.connect(host, ControlChannel.PORT_DEFAULT) { paired ->
            if (!paired) return@connect
            ch.setMode("watch")
            ch.startStream(1920, 1080, 60, "h264", 40) { videoPort ->
                // UDP socket bound locally; the PC sends fragments to the
                // address it saw on the control channel. A first ping packet
                // to the PC's video port punches through most NATs.
                val socket = DatagramSocket()
                InetAddress.getByName(host)
                decoder = VideoDecoder(surface, "h264")
                decoder?.start(1920, 1080)
                receiver = VideoReceiver(socket, onFrame = { frame ->
                    decoder?.submit(frame)
                }, onLoss = { f, frag -> ch.nack(f, frag) }).also { it.start() }
            }
        }
    }

    private fun teardown() {
        receiver?.stop(); receiver = null
        decoder?.stop(); decoder = null
        control?.close(); control = null
    }

    companion object { const val EXTRA_HOST = "host" }
}
