# Roadmap

## v0.1 — scaffold (current)
- [x] Repository, architecture, protocol draft
- [x] PC server skeleton: REST API, dashboard, signaling WS, mDNS advertisement
- [x] Game detection: Steam VDF parsing, generic path scan, Roblox/curated entries
- [x] Android client skeleton: control client, MediaCodec decode loop, mode manager UI
- [x] CI: rust check + clippy + android assemble

## v0.2 — first pixels
- [ ] Windows capture (DXGI desktop duplication) + NVENC encode behind `Encoder` trait
- [ ] UDP fragment transport with NACK retransmit
- [ ] End-to-end "Watch" mode (desktop -> headset) — simplest full path, proves the pipe
- [ ] USB tethering transport via adb forward

## v0.3 — PCVR
- [ ] Headset-side VR compositor (OpenXR on Android / Quest) with decoded frame submission
- [ ] Controller + headset pose tracking over binary input channel
- [ ] SteamVR/OpenXR bridge so any SteamVR title sees a virtual HMD
- [ ] Broadcast mode (headset compositor capture -> PC spectator window)

## v0.4 — polish
- [ ] macOS backend (ScreenCaptureKit + VideoToolbox)
- [ ] AMF / QSV encoders, AV1 where hardware allows
- [ ] Foveated encoding, bitrate ladder, auto-quality based on measured RTT/loss
- [ ] Installer + signed releases (MSI, dmg, APK on GitHub Releases)

## Non-goals
- Cloud/relay streaming (this is a LAN-first tool)
- Accounts, telemetry, region gating
- Replacing SteamVR's driver ecosystem — we bridge to it
