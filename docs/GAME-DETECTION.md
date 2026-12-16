# Game detection

Goal: the user opens the dashboard or the headset app, sees their games, taps one.
No paths to remember.

## Sources

### Steam (all platforms)

1. Read `steamapps/libraryfolders.vdf` (located via registry on Windows,
   `~/.local/share/Steam` on Linux, `~/Library/Application Support/Steam` on macOS).
2. Every folder entry -> parse each `appmanifest_*.acf`:
   - `appid`, `name`, `installdir`, `SizeOnDisk`, `LastUpdated`.
3. VR flag: title appears in the cached Steam category data (`VR Support`).
   v0 heuristic: app id present in the bundled `known_vr.json` + manifest tags;
   v1: query the Steam appdetails endpoint once per library and cache for 24 h.
4. Launch via `steam://run/<appid>` (works cross-platform; Steam handles VR runtime).

### Roblox (special case)

Roblox is not a store app with a VR checkbox, so it is curated:

- **Windows** — `%LOCALAPPDATA%\Roblox` or registry key `HKCU\Software\Roblox`;
  launch through the Roblox player with the VR flow documented in the
  [streaming notes](PROTOCOL.md). If SteamVR/OpenXR is active, Roblox's built-in
  VR mode engages; Mi Better Link sets the process environment so the headset is
  the OpenXR default for that launch only.
- **macOS** — `/Applications/Roblox.app` via Spotlight query.

### Generic scan

- Windows: `Program Files`, `Program Files (x86)`, `%LOCALAPPDATA%\Programs` —
  match `.exe` names against the bundled VR-title heuristics list.
- macOS: `/Applications`, `~/Applications` — match `.app` bundles.
- Registry uninstall keys (`HKLM\...\Uninstall`) provide display names when folder
  names are cryptic.

### Manual add

Any executable can be added from the dashboard ("Add game" card). Stored in
`mibl.toml` under `[[custom_games]]`. It appears with the same card UI, and can be
marked "launches VR runtime" so the stream starts automatically.

## Data model

```rust
pub struct GameEntry {
    pub id: String,        // stable: "steam:<appid>" | "custom:<uuid>" | "exe:<path-hash>"
    pub name: String,
    pub source: GameSource, // Steam | Registry | Path | Custom
    pub vr: bool,          // known/likely VR support
    pub launch: LaunchCmd, // enum: SteamRun(u32) | Exe { path, args } | Protocol(String)
    pub icon: Option<PathBuf>,
    pub last_played: Option<i64>,
}
```

Detection runs on a background thread every 60 s (and on demand via the dashboard
refresh button); results are cached in memory and sorted: VR titles first, then
last played, then alphabetical.
