# Wire protocol v0 (draft)

Two transports, three channels. All multi-byte integers are **little-endian**.

## 1. Control channel (TCP or WebSocket, JSON lines)

Used for pairing, capability exchange, session commands. Human-readable on purpose.

### Pairing

```json
{"t":"hello","name":"Quest 3","app":"mibl/0.1.0","caps":{"codecs":["h264","hevc"],"maxW":2432,"maxH":2448,"maxFps":120}}
{"t":"welcome","name":"MI-PC","protocol":0,"session":"8f14..."}
{"t":"pair","pin":"482913"}
{"t":"paired"}
```

### Session commands (headset -> PC)

```json
{"t":"list_games"}
{"t":"launch","game":"745890"}
{"t":"set_mode","mode":"pcvr"}          // pcvr | broadcast | watch
{"t":"start_stream","w":2432,"h":2448,"fps":90,"codec":"h264","bitrate":150,"pairing":"off"}
{"t":"pause"} / {"t":"resume"} / {"t":"stop"}
```

### Responses (PC -> headset)

```json
{"t":"games","items":[{"id":"745890","name":"Skyrim VR","src":"steam","vr":true,"icon":"..."}]}
{"t":"stream_started","udp_port":9421,"ssrc":123456789}
{"t":"error","code":"GAME_NOT_FOUND","msg":"..."}
```

## 2. Video channel (UDP)

12-byte header followed by codec payload slices. A frame is split into
`MTU-sized` fragments; reassembly on the client.

```
offset  size  field
0       4     magic  0x4D49424C  ("MIBL")
4       4     frame_id (wraps)
8       2     frag_index
10      2     frag_count
-- payload: H.264/H.265 NAL slice bytes
```

- Retransmission: NACK-based (`{"t":"nack","frame":N,"frag":M}` on control channel),
  no FEC in v0 (add forward error correction in v1 for Wi-Fi loss).
- Broadcast channel (headset -> PC) uses the same header, opposite direction,
  separate `ssrc` announced in `stream_started`.

## 3. Input channel (multiplexed on control, binary frames)

Trackers/inputs must be cheap, so once streaming starts the control WS switches to
binary frames: `[u8 msg_type][payload]` with fixed-size structs (pose = 7 floats,
buttons bitmask = u32, axes = 4 floats). JSON stays for lifecycle only.

## Ports

| Port | Purpose |
| --- | --- |
| 9420/tcp | dashboard + REST + signaling WS |
| 9421/udp | PC -> headset video |
| 9422/udp | headset -> PC broadcast |

All ports are configurable in `mibl.toml`; discovery advertises the chosen ones.
