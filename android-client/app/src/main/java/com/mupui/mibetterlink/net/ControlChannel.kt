package com.mupui.mibetterlink.net

import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import org.json.JSONArray
import org.json.JSONObject
import java.util.concurrent.TimeUnit

/**
 * Control channel: WebSocket to the PC server (`/ws/headset`), JSON messages
 * per docs/PROTOCOL.md. Lifecycle: hello -> welcome -> (pair) -> commands.
 *
 * Server replies handled here: welcome, paired, games, stream_started, ok, error.
 */
class ControlChannel(private val statusUpdater: (String) -> Unit) {

    private val client = OkHttpClient.Builder()
        .connectTimeout(4, TimeUnit.SECONDS)
        .readTimeout(0, TimeUnit.MILLISECONDS)
        .build()

    private var ws: WebSocket? = null
    private var gamesCallback: ((List<GameInfo>) -> Unit)? = null
    private var streamReadyCallback: ((videoPort: Int) -> Unit)? = null

    data class GameInfo(val id: String, val name: String, val src: String, val vr: Boolean)

    fun connect(host: String, port: Int, onDone: (Boolean) -> Unit) {
        val request = Request.Builder().url("ws://$host:$port/ws/headset").build()
        ws = client.newWebSocket(request, object : WebSocketListener() {
            override fun onOpen(webSocket: WebSocket, response: Response) {
                // Spec: hello with capabilities; Quest 3-class panel ceilings.
                val caps = JSONObject()
                    .put("codecs", JSONArray().put("h264").put("hevc"))
                    .put("maxW", 2432)
                    .put("maxH", 2448)
                    .put("maxFps", 120)
                val hello = JSONObject()
                    .put("t", "hello")
                    .put("name", android.os.Build.MODEL ?: "Quest")
                    .put("app", "mibl-android/0.1.0")
                    .put("caps", caps)
                webSocket.send(hello.toString())
                onDone(true)
            }

            override fun onMessage(webSocket: WebSocket, text: String) {
                handleServerMessage(JSONObject(text))
            }

            override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
                statusUpdater("Connection failed: ${t.message}")
            }
        })
    }

    private fun handleServerMessage(msg: JSONObject) {
        when (msg.optString("t")) {
            "welcome" -> statusUpdater("Paired with ${msg.optString("name")}")
            "games" -> {
                val items = msg.optJSONArray("items") ?: JSONArray()
                val games = (0 until items.length()).mapNotNull { i ->
                    val g = items.optJSONObject(i) ?: return@mapNotNull null
                    GameInfo(
                        id = g.optString("id"),
                        name = g.optString("name"),
                        src = g.optString("src"),
                        vr = g.optBoolean("vr"),
                    )
                }
                gamesCallback?.invoke(games)
            }
            "stream_started" -> {
                val port = msg.optInt("udp_port", 0)
                if (port > 0) streamReadyCallback?.invoke(port)
            }
            "error" -> statusUpdater("Server error: ${msg.optString("code")}")
        }
    }

    fun listGames(callback: (List<GameInfo>) -> Unit) {
        gamesCallback = callback
        ws?.send(JSONObject().put("t", "list_games").toString())
    }

    fun setMode(mode: String) {
        ws?.send(JSONObject().put("t", "set_mode").put("mode", mode).toString())
    }

    fun startStream(w: Int, h: Int, fps: Int, codec: String, bitrateMbps: Int,
                    onReady: (videoPort: Int) -> Unit) {
        streamReadyCallback = onReady
        ws?.send(
            JSONObject()
                .put("t", "start_stream")
                .put("w", w).put("h", h).put("fps", fps)
                .put("codec", codec).put("bitrate", bitrateMbps)
                .toString()
        )
    }

    fun nack(frame: Int, frag: Int) {
        ws?.send(
            JSONObject().put("t", "nack").put("frame", frame).put("frag", frag).toString()
        )
    }

    fun close() {
        ws?.close(1000, "bye")
        client.dispatcher.executorService.shutdown()
    }

    companion object {
        const val PORT_DEFAULT = 9420
    }
}
