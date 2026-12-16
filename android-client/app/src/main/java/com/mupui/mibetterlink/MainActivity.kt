package com.mupui.mibetterlink

import android.os.Bundle
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.TextView
import android.widget.Toast
import androidx.appcompat.app.AppCompatActivity
import com.mupui.mibetterlink.net.ControlChannel

/**
 * Launcher screen: enter the PC address (auto-discovery lands in v0.2 via
 * mDNS, docs/ROADMAP.md), pair, browse detected games, pick a mode.
 */
class MainActivity : AppCompatActivity() {

    private lateinit var control: ControlChannel
    private lateinit var statusView: TextView
    private lateinit var gamesView: TextView

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(48, 64, 48, 48)
        }

        val title = TextView(this).apply {
            text = "Mi Better Link"
            textSize = 28f
        }
        statusView = TextView(this).apply { text = "Not connected"; textSize = 15f }
        gamesView = TextView(this).apply { textSize = 14f }

        val hostInput = EditText(this).apply {
            hint = "PC address (e.g. 192.168.1.20)"
            singleLine = true
        }
        val connectBtn = Button(this).apply { text = "Connect" }
        val watchBtn = Button(this).apply { text = "Watch PC (desktop in VR)"; isEnabled = false }
        val pcvrBtn = Button(this).apply { text = "PCVR mode (v0.3)"; isEnabled = false }

        root.addView(title)
        root.addView(statusView)
        root.addView(hostInput)
        root.addView(connectBtn)
        root.addView(watchBtn)
        root.addView(pcvrBtn)
        root.addView(gamesView)
        setContentView(root)

        control = ControlChannel(statusUpdater = { runOnUiThread(it) })

        connectBtn.setOnClickListener {
            val host = hostInput.text.toString().trim()
            if (host.isEmpty()) {
                Toast.makeText(this, "Enter the PC address", Toast.LENGTH_SHORT).show()
                return@setOnClickListener
            }
            statusView.text = "Connecting to $host …"
            control.connect(host, ControlChannel.PORT_DEFAULT) { paired ->
                runOnUiThread {
                    statusView.text = if (paired) "Connected" else "Connection failed"
                    watchBtn.isEnabled = paired
                    pcvrBtn.isEnabled = paired
                    showGames()
                }
            }
        }

        watchBtn.setOnClickListener {
            startActivity(
                android.content.Intent(this, WatchActivity::class.java)
                    .putExtra(WatchActivity.EXTRA_HOST, hostInput.text.toString().trim())
            )
        }
        pcvrBtn.setOnClickListener {
            statusView.text = "PCVR compositor lands in v0.3 — Watch mode works today."
        }
    }

    private fun showGames() {
        control.listGames { games ->
            runOnUiThread {
                gamesView.text = if (games.isEmpty()) {
                    "No games detected yet (is the dashboard server running?)"
                } else {
                    games.joinToString("\n") { g ->
                        (if (g.vr) "[VR] " else "") + g.name + "  (" + g.id + ")"
                    }
                }
            }
        }
    }

    override fun onDestroy() {
        control.close()
        super.onDestroy()
    }
}
