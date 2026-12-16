# Architecture

Mi Better Link is split into a **PC server** (Rust) and a **headset client** (Kotlin APK), talking over three channels.

```
+-----------------------------------+          +-----------------------------------+
|            PC SERVER              |          |          HEADSET (Quest APK)      |
|                                   |          |                                   |
|  +-----------+   +-------------+  |          |  +--------------+  +-----------+  |
|  | discovery |   |  dashboard  |  |  Control  |  | ControlClient|  | Decoder   |  |
|  | (steam,   |   | (web UI,    |<-+--  TCP/WS -+->|              |  | (Media-   |  |
|  | registry, |   |  REST API)  |  |  (JSON)   |  +------+-------+  |  Codec)   |  |
|  | paths)    |   +------+------+  |          |         |          +-----+-----+  |
|  +-----------+          |         |          |         v                |         |
|                         v         |          |  +--------------+        v         |
|  +---------------------+------+   |          |  | ModeManager  |  +-----------+  |
|  |        STREAM ENGINE       |   |  Video   |  | PCVR /       |  | Surface   |  |
|  |  capture -> encode -> pack |---+-- UDP/SRT->  | Broadcast /  |->| to Compos |  |
|  |  (NVENC/AMF/QSV/VT)        |   |          |  | Watch        |  |           |  |
|  +----------------------------+   |          |  +--------------+  +-----------+  |
|                                   |          |                                   |
|  +----------------------------+   |          |                                   |
|  |  BROADCAST ENGINE (rev)    |<--+-- UDP ---+--- headset screen capture        |
|  +----------------------------+   |          |                                   |
+-----------------------------------+          +-----------------------------------+
```

## Components

### 1. `mibl-core`
Shared types: configuration (serde), wire protocol messages, session state machine
(`Idle -> Pairing -> Handshake -> Streaming -> Paused -> Closed`). No I/O here —
platforms embed it.

### 2. `mibl-discovery`
Game detection. Pure functions that return `Vec<GameEntry>`:

- `steam.rs` — walks Steam libraries (`libraryfolders.vdf`), parses `appmanifest_*.acf`,
  marks VR titles from the app's `tags`/category data and provides `steam://run/<id>` launch.
- `platform.rs` — per-OS install roots: Windows (`Program Files`, `%LOCALAPPDATA%`,
  registry uninstall keys) and macOS (`/Applications`, `~/Applications`, Spotlight queries).
- `known.rs` — well-known titles with curated detection (Roblox, SteamVR, etc.).

### 3. `mibl-server`
Tokio/axum binary. Hosts:

- **Dashboard** — serves `dashboard/index.html` at `http://localhost:9420`.
- **REST API** — `/api/status`, `/api/games`, `/api/games/{id}/launch`, `/api/mode`, `/api/settings`.
- **Signaling WS** — `/ws/headset`: pairing, capability exchange, session lifecycle.
- **Stream engine hooks** — trait `Encoder` / `Capture` implemented per platform
  (NVENC + DXGI on Windows, VideoToolbox + ScreenCaptureKit on macOS). The MVP ships
  the plumbing and a software fallback; hardware backends land incrementally.
- **Discovery** — mDNS service `_mibl._tcp.local.<port>`, plus QR/pin-code pairing
  data exposed on the dashboard.

### 4. Android client
Single Gradle app module. `ModeManager` switches between:

- **PCVR** — receive UDP video -> `MediaCodec` hardware decode -> render to
  `SurfaceTexture` in the VR compositor loop; controllers send input over the control channel.
- **Broadcast** — capture the composited frame (`VirtualDisplay` on the render surface)
  and send it back to the PC for the spectator window / recording.
- **Watch** — reverse direction: PC desktop capture is streamed, headset decodes as a
  flat/quadrant view without starting a VR runtime session.

## Latency budget (target, Wi-Fi 6, 90 Hz)

| Stage | Target |
| --- | --- |
| Capture + encode (PC) | 6-9 ms |
| Network transport | 2-5 ms LAN |
| Decode (headset) | 4-7 ms |
| Compositor + display | 11 ms (1 frame @ 90 Hz) |
| **Total motion-to-photon** | **< 30 ms** |

USB tethering removes the network stage entirely; that is the "lowest latency" preset.

## Design rules

1. **Performance first** — no allocations in the hot path, zero-copy packet packing,
   hardware encoders always preferred, software fallback only for CI.
2. **Simple always wins** — every feature must fit the 3-mode / 5-slider UI or it goes
   into an "Advanced" JSON export, not the main screen.
3. **No accounts, no cloud, no region checks** — LAN-only by default; the app must work
   fully offline after install.
