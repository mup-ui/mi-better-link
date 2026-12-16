<h1 align="center">Mi Better Link</h1>

<p align="center">
  <b>Performance-first, no-nonsense PCVR streaming for Quest, Windows 10/11 and macOS.</b><br/>
  Inspired by ALVR, Quest Link and Steam Link — built to make PCVR <i>stupidly easy</i>.
</p>

<p align="center">
  <a href="docs/ARCHITECTURE.md">Architecture</a> ·
  <a href="docs/PROTOCOL.md">Wire protocol</a> ·
  <a href="docs/GAME-DETECTION.md">Game detection</a> ·
  <a href="docs/ROADMAP.md">Roadmap</a> ·
  <a href="docs/BUILDING.md">Building</a>
</p>

---

## Why

Setting up PCVR today means fighting installers, drivers, accounts, region walls and 15-tab settings screens. **Mi Better Link** is one PC app + one headset APK that:

1. **Finds your games for you** — auto-scans Steam, installed VR titles and common stores, shows them as one-tap cards.
2. **Links with almost zero friction** — same-network auto-discovery (mDNS), QR code pairing, or a 6-digit code. Wi-Fi or USB.
3. **Streams fast** — hardware encode on PC (NVENC / AMF / QSV / VideoToolbox), hardware decode on headset (H.264 / HEVC / AV1 where supported), UDP transport tuned for latency, optional USB-C tethering for the lowest possible delay.
4. **Just works** — a clean dark dashboard with three modes and five sliders. Nothing else.

> Status: **active development / MVP scaffold**. The full real-time encode pipeline is being wired behind clean interfaces (see [Roadmap](docs/ROADMAP.md)). Everything described here is the architecture we are building in the open — contributions welcome.

## Modes

| Mode | What it does |
| --- | --- |
| **PCVR** | Full PCVR streaming: the headset renders nothing heavy — PC encodes the game, headset decodes + tracks controllers. Play Roblox VR, SteamVR titles, anything. |
| **Broadcast** | Mirror what the headset user sees onto the PC screen in real time (spectator window) — friends can watch, you can record. |
| **Watch** | The headset streams a low-latency "what's happening on my PC" view back: desktop sharing / game preview inside VR without launching SteamVR. |

## Game detection

The PC app continuously scans:

- **Steam** — parses `libraryfolders.vdf` + `appmanifest_*.acf`, flags titles with the `VR Support` category, offers one-click "Play in VR" launch.
- **Generic installs** — common install roots (`Program Files`, `%LOCALAPPDATA%`), including **Roblox** (detected via its install path / registry, launched with the VR-safe flow documented in [GAME-DETECTION.md](docs/GAME-DETECTION.md)).
- **Manual add** — point at any `.exe` / app bundle; it shows up as a card like everything else.

Details: [docs/GAME-DETECTION.md](docs/GAME-DETECTION.md).

## Linking methods (all built in)

| Method | Latency | Notes |
| --- | --- | --- |
| Auto-discover (same Wi-Fi) | ~0 setup | Headset and PC find each other via mDNS |
| QR / 6-digit pairing | ~5 s | For congested networks |
| Manual IP | fallback | Always available |
| USB-C tethering | lowest | ADB-forwarded transport, no router in the middle |

No region restrictions, no accounts, no cloud. Everything runs on your LAN — the app never phones home. If your network blocks discovery, any of the other three methods still work.

## Repository layout

```
pc-server/            Rust workspace (Windows 10/11 + macOS)
  crates/mibl-core        config, wire protocol, session state
  crates/mibl-discovery   game detection (Steam VDF, registry, paths)
  crates/mibl-server      HTTP/WebSocket server + signaling
  dashboard/              single-file dark web dashboard (served by the server)
android-client/       Kotlin Gradle project -> standalone Quest APK
docs/                 architecture, protocol, detection, roadmap, building
.github/workflows/    CI
```

## Quickstart (once releases land)

```bash
# PC (Windows / macOS) — download the release, or:
cargo run --release -p mibl-server
# Dashboard opens at http://localhost:9420

# Headset — sideload the APK:
adb install android-client/app-release.apk
```

Then: open Mi Better Link on the headset → it finds your PC → pick a game → Play.

## Compared to...

| | Mi Better Link | ALVR | Quest Link | Steam Link |
| --- | --- | --- | --- | --- |
| Setup steps | 1 (auto-discover) | many | requires Meta account/region | moderate |
| UI complexity | 3 modes, 5 sliders | expert-grade | locked-down | moderate |
| Game finder | built in | Steam only | Meta store | Steam only |
| Broadcast/spectator | built-in mode | partial | partial | no |
| Open source | yes (MIT) | yes | no | client only |

## License

MIT — see [LICENSE](LICENSE).
