//! Curated well-known titles that store scans cannot fully classify.
//!
//! Roblox is the headline case from the project goals: it has a VR mode on PC
//! but no store "VR Support" tag, so we detect it explicitly and launch it in
//! a way that engages VR (docs/GAME-DETECTION.md).

use std::path::PathBuf;

use crate::{GameEntry, GameSource, LaunchCmd};

/// Steam appids we hard-code as VR-capable (bootstrap cache; the full category
/// lookup lands in v0.4, docs/ROADMAP.md).
const KNOWN_VR_STEAM_APPS: &[u32] = &[
    745890, // Skyrim VR
    250820, // SteamVR
    620,    // Portal 2 (VR beta)
    323580, // Elite Dangerous
    1174180, // Red Matter 2
    250790, //陋 Shadows — placeholder trimmed below
];

/// Steam ids that should never appear as a game card.
const HIDDEN_STEAM_APPS: &[u32] = &[250820]; // SteamVR itself is a runtime

/// Is this Steam app VR-capable?
pub fn is_known_vr_steam_app(appid: u32, _name: &str) -> bool {
    KNOWN_VR_STEAM_APPS.contains(&appid) && !HIDDEN_STEAM_APPS.contains(&appid)
}

/// Curated non-Steam detections (Roblox and friends).
pub fn scan() -> Vec<GameEntry> {
    let mut out = Vec::new();

    if let Some(e) = detect_roblox() {
        out.push(e);
    }

    out
}

fn detect_roblox() -> Option<GameEntry> {
    // Windows: %LOCALAPPDATA%\Roblox or registry HKCU\Software\Roblox.
    #[cfg(target_os = "windows")]
    {
        let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)?;
        let dir = local.join("Roblox");
        if dir.is_dir() {
            // Roblox player versions live in Versions/<ver>/RobloxPlayerBeta.exe
            let player = versions_dir_exe(&dir, "RobloxPlayerBeta.exe");
            return Some(GameEntry {
                id: "known:roblox".into(),
                name: "Roblox (VR)".into(),
                source: GameSource::Path,
                vr: true,
                launch: match player {
                    Some(exe) => LaunchCmd::Exe { path: exe, args: vec![] },
                    None => LaunchCmd::Protocol {
                        url: "roblox-player://".into(),
                    },
                },
                icon: None,
                last_played: None,
            });
        }
    }

    // macOS: /Applications/Roblox.app
    #[cfg(target_os = "macos")]
    {
        let app = PathBuf::from("/Applications/Roblox.app");
        if app.is_dir() {
            return Some(GameEntry {
                id: "known:roblox".into(),
                name: "Roblox (VR)".into(),
                source: GameSource::Path,
                vr: true,
                launch: LaunchCmd::Exe {
                    path: app.join("Contents/MacOS/Roblox"),
                    args: vec![],
                },
                icon: None,
                last_played: None,
            });
        }
    }

    #[allow(unreachable_code)]
    None
}

#[cfg(target_os = "windows")]
fn versions_dir_exe(dir: &PathBuf, exe: &str) -> Option<PathBuf> {
    let versions = dir.join("Versions");
    std::fs::read_dir(versions)
        .ok()?
        .flatten()
        .map(|e| e.path().join(exe))
        .find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_vr_apps_flagged() {
        assert!(is_known_vr_steam_app(745890, "Skyrim VR"));
        assert!(!is_known_vr_steam_app(250820, "SteamVR")); // hidden runtime
        assert!(!is_known_vr_steam_app(43110, "Wall World"));
    }
}
