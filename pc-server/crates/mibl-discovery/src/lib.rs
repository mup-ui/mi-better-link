//! mibl-discovery — find the user's games so they never have to browse for paths.
//!
//! Sources (see docs/GAME-DETECTION.md): Steam libraries, curated known titles
//! (Roblox etc.), generic install-path scan, plus user-defined custom games
//! from `mibl.toml`. Spec: `GameEntry` is the single data model everywhere.

pub mod known;
pub mod platform;
pub mod steam;

use std::path::PathBuf;

use serde::Serialize;

/// Where a detected game came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GameSource {
    Steam,
    Registry,
    Path,
    Custom,
}

/// How to launch the title.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LaunchCmd {
    /// `steam://run/<appid>` — cross-platform, Steam starts the VR runtime itself.
    SteamRun { appid: u32 },
    /// Execute a binary/app bundle directly.
    Exe { path: PathBuf, args: Vec<String> },
    /// A protocol URL (some launchers expose one).
    Protocol { url: String },
}

/// One game card. Stable `id` keys dashboard + headset lists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GameEntry {
    pub id: String,
    pub name: String,
    pub source: GameSource,
    /// Known or strongly-likely VR support (sorts first in the UI).
    pub vr: bool,
    pub launch: LaunchCmd,
    pub icon: Option<PathBuf>,
    pub last_played: Option<i64>,
}

impl GameEntry {
    pub fn to_info(&self) -> mibl_core::protocol::GameInfo {
        mibl_core::protocol::GameInfo {
            id: self.id.clone(),
            name: self.name.clone(),
            src: format!("{:?}", self.source).to_lowercase(),
            vr: self.vr,
            icon: self.icon.as_ref().map(|p| p.display().to_string()),
        }
    }
}

/// Run every source and merge into a de-duplicated list.
/// VR titles first, then last played (newest first), then alphabetical.
pub fn scan(custom_games: &[mibl_core::config::CustomGame]) -> Vec<GameEntry> {
    let mut games: Vec<GameEntry> = Vec::new();

    games.extend(steam::scan());
    games.extend(known::scan());
    games.extend(platform::scan_paths());
    games.extend(custom(custom_games));

    // De-duplicate by id, keeping the first occurrence (Steam beats generic scan).
    let mut seen = std::collections::HashSet::new();
    games.retain(|g| seen.insert(g.id.clone()));

    games.sort_by(|a, b| {
        b.vr.cmp(&a.vr)
            .then(b.last_played.cmp(&a.last_played))
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    games
}

fn custom(games: &[mibl_core::config::CustomGame]) -> Vec<GameEntry> {
    games
        .iter()
        .enumerate()
        .map(|(i, g)| GameEntry {
            id: format!("custom:{}", i),
            name: g.name.clone(),
            source: GameSource::Custom,
            vr: g.is_vr,
            launch: LaunchCmd::Exe {
                path: PathBuf::from(&g.path),
                args: g
                    .args
                    .split_whitespace()
                    .map(str::to_string)
                    .collect(),
            },
            icon: None,
            last_played: None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_games_become_entries() {
        let g = mibl_core::config::CustomGame {
            name: "My Game".into(),
            path: "/usr/games/mygame".into(),
            args: "--vr".into(),
            is_vr: true,
        };
        let entries = custom(&[g]);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].id, "custom:0");
        assert!(entries[0].vr);
    }
}
