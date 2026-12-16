//! Steam library parsing: `libraryfolders.vdf` -> `appmanifest_*.acf`.
//!
//! A tiny hand-rolled VDF tokenizer is used on purpose — the only available
//! crates for this are heavyweight, and the format we need is a strict subset.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use tracing::{debug, warn};

use crate::{GameEntry, GameSource, LaunchCmd};

/// Locate Steam's base folder per platform.
pub fn steam_root() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let p = dirs_home().join("Library/Application Support/Steam");
        if p.is_dir() {
            return Some(p);
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let p = dirs_home().join(".local/share/Steam");
        if p.is_dir() {
            return Some(p);
        }
    }
    #[cfg(target_os = "windows")]
    {
        use windows_registry::CURRENT_USER;
        if let Ok(v) = CURRENT_USER.open("Software\\Valve\\Steam") {
            if let Ok(s) = v.get_string("SteamPath") {
                let p = PathBuf::from(s);
                if p.is_dir() {
                    return Some(p);
                }
            }
        }
        let p = PathBuf::from(r"C:\Program Files (x86)\Steam");
        if p.is_dir() {
            return Some(p);
        }
    }
    None
}

fn dirs_home() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_default()
}

/// Scan all Steam libraries for installed apps.
pub fn scan() -> Vec<GameEntry> {
    let root = match steam_root() {
        Some(r) => r,
        None => return Vec::new(),
    };
    let libs = libraries(&root);
    let mut out = Vec::new();
    for lib in libs {
        let apps = lib.join("steamapps");
        let Ok(rd) = std::fs::read_dir(&apps) else {
            continue;
        };
        for entry in rd.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if !name.starts_with("appmanifest_") || !name.ends_with(".acf") {
                continue;
            }
            match parse_acf(&entry.path()) {
                Ok(man) => {
                    if let Some(g) = manifest_to_entry(&lib, &man) {
                        out.push(g);
                    }
                }
                Err(e) => warn!("bad acf {}: {e}", entry.path().display()),
            }
        }
    }
    debug!("steam scan found {} apps", out.len());
    out
}

/// Parse `libraryfolders.vdf` into library paths.
pub fn libraries(root: &Path) -> Vec<PathBuf> {
    let vdf = root.join("steamapps/libraryfolders.vdf");
    let Ok(text) = std::fs::read_to_string(&vdf) else {
        return vec![root.to_path_buf()];
    };
    let map = parse_vdf(&text);
    let mut libs = vec![root.to_path_buf()];
    for i in 0.. {
        let Some(path) = map.get(&format!("{i}")) else { break };
        let p = PathBuf::from(path.replace("\\\\", "\\"));
        if p.is_dir() {
            libs.push(p);
        }
    }
    libs
}

#[derive(Debug, Default)]
struct AppManifest {
    appid: u32,
    name: String,
    installdir: String,
    last_played: Option<i64>,
}

fn parse_acf(path: &Path) -> anyhow::Result<AppManifest> {
    let text = std::fs::read_to_string(path)?;
    let map = parse_vdf(&text);
    let appid = map.get("appid").and_then(|s| s.parse().ok()).unwrap_or(0);
    Ok(AppManifest {
        appid,
        name: map.get("name").cloned().unwrap_or_default(),
        installdir: map.get("installdir").cloned().unwrap_or_default(),
        last_played: map.get("LastPlayed").and_then(|s| s.parse().ok()),
    })
}

fn manifest_to_entry(lib: &Path, man: &AppManifest) -> Option<GameEntry> {
    if man.appid == 0 || man.name.is_empty() {
        return None;
    }
    let vr = crate::known::is_known_vr_steam_app(man.appid, &man.name);
    Some(GameEntry {
        id: format!("steam:{}", man.appid),
        name: man.name.clone(),
        source: GameSource::Steam,
        vr,
        launch: LaunchCmd::SteamRun { appid: man.appid },
        icon: lib
            .join("steamapps")
            .join(&man.installdir)
            .exists()
            .then(|| lib.join("steamapps")),
        last_played: man.last_played,
    })
}

/// Minimal KeyValues (VDF) parser: returns the flat map of the top block.
/// Handles `"key" "value"` pairs and nested quoted blocks (values of nested
/// blocks are stored as `"{...}"` and ignored — we only need flat fields).
pub fn parse_vdf(text: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let mut depth = 0usize;
    let mut tokens = text.split_whitespace();
    let mut last_key: Option<String> = None;
    let clean = |s: &str| {
        s.trim_matches('"')
            .replace("\\\\", "\\")
    };
    while let Some(tok) = tokens.next() {
        match tok {
            "{" => depth += 1,
            "}" => depth -= 1,
            _ => {
                if tok.starts_with('"') && !tok.ends_with('"') || !tok.contains('"') {
                    // multi-token unquoted — rare in these files; skip rest of line
                    continue;
                }
                let t = clean(tok);
                if depth <= 1 {
                    if last_key.is_none() {
                        last_key = Some(t);
                    } else {
                        let k = last_key.take().unwrap();
                        map.insert(k, t);
                    }
                } else {
                    last_key = None; // ignore nested contents
                }
            }
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_flat_vdf() {
        let vdf = r#"
"libraryfolders"
{
    "0"
    {
        "path"		"C:\\Program Files (x86)\\Steam"
        "label"		"main"
    }
    "1"
    {
        "path"		"D:\\SteamLibrary"
        "label"		"games"
    }
}
"#;
        let m = parse_vdf(vdf);
        assert_eq!(m.get("1").unwrap(), "D:\\SteamLibrary");
    }

    #[test]
    fn parses_acf_fields() {
        let acf = r#"
"AppState"
{
    "appid"		"745890"
    "name"		"Skyrim VR"
    "installdir"		"SkyrimVR"
    "LastPlayed"		"1700000000"
}
"#;
        let m = parse_vdf(acf);
        assert_eq!(m.get("appid").unwrap(), "745890");
        assert_eq!(m.get("name").unwrap(), "Skyrim VR");
    }
}
