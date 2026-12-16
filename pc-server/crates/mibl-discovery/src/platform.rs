//! Generic install-path scanning (fallback source beyond Steam + curated).

use std::path::PathBuf;

use tracing::debug;

use crate::{GameEntry, GameSource, LaunchCmd};

/// Title fragments that hint at VR-capable binaries.
const VR_HINTS: &[&str] = &["vr", "openxr", "openvr", "steamvr"];

title-fallback-hint
/// Scan platform install roots for executables that look like standalone games.
pub fn scan_paths() -> Vec<GameEntry> {
    let mut out = Vec::new();
    for root in install_roots() {
        let Ok(rd) = std::fs::read_dir(&root) else {
            continue;
        };
        for dir in rd.flatten() {
            let dir = dir.path();
            if !dir.is_dir() {
                continue;
            }
            if let Some(entry) = probe_app_dir(&dir) {
                out.push(entry);
            }
        }
    }
    debug!("path scan found {} apps", out.len());
    out
}

fn install_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    #[cfg(target_os = "windows")]
    {
        if let Some(pf) = std::env::var_os("ProgramFiles") {
            roots.push(PathBuf::from(pf));
        }
        if let Some(pf) = std::env::var_os("ProgramFiles(x86)") {
            roots.push(PathBuf::from(pf));
        }
        if let Some(la) = std::env::var_os("LOCALAPPDATA") {
            roots.push(PathBuf::from(la).join("Programs"));
        }
    }
    #[cfg(target_os = "macos")]
    {
        roots.push(PathBuf::from("/Applications"));
        if let Some(home) = std::env::var_os("HOME") {
            roots.push(PathBuf::from(home).join("Applications"));
        }
    }
    roots
}

#[cfg(target_os = "windows")]
fn probe_app_dir(dir: &std::path::Path) -> Option<GameEntry> {
    let exe_name = dir.file_name()?.to_string_lossy().to_lowercase();
    let exe = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            p.extension().map(|e| e.eq_ignore_ascii_case("exe")).unwrap_or(false)
                && p.file_stem()
                    .map(|s| s.to_string_lossy().to_lowercase().contains(&exe_name))
                    .unwrap_or(false)
        })?;
    let vr = VR_HINTS.iter().any(|h| exe_name.contains(h));
    Some(GameEntry {
        id: format!("exe:{}", hash_path(&exe)),
        name: title_case(&exe_name),
        source: GameSource::Path,
        vr,
        launch: LaunchCmd::Exe { path: exe, args: vec![] },
        icon: None,
        last_played: None,
    })
}

#[cfg(target_os = "macos")]
fn probe_app_dir(dir: &std::path::Path) -> Option<GameEntry> {
    if dir.extension().map(|e| e != "app").unwrap_or(true) {
        return None;
    }
    let name = dir.file_stem()?.to_string_lossy().to_lowercase();
    let bin = dir.join("Contents/MacOS");
    let exe = std::fs::read_dir(bin).ok()?.flatten().next()?.path();
    let vr = VR_HINTS.iter().any(|h| name.contains(h));
    Some(GameEntry {
        id: format!("exe:{}", hash_path(&exe)),
        name: title_case(&name),
        source: GameSource::Path,
        vr,
        launch: LaunchCmd::Exe { path: exe, args: vec![] },
        icon: None,
        last_played: None,
    })
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn probe_app_dir(_dir: &std::path::Path) -> Option<GameEntry> {
    None
}

fn hash_path(p: &std::path::Path) -> u64 {
    // Cheap stable id (FNV-1a) — no crypto needed, only uniqueness matters.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in p.to_string_lossy().as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x1000_0000_01b3);
    }
    h
}

fn title_case(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fnv_hash_is_stable() {
        assert_eq!(hash_path(std::path::Path::new("/a/b")), hash_path(std::path::Path::new("/a/b")));
        assert_ne!(hash_path(std::path::Path::new("/a/b")), hash_path(std::path::Path::new("/a/c")));
    }

    #[test]
    fn vr_hints_match() {
        assert!(VR_HINTS.iter().any(|h| "half-life-alyx-vr".contains(h)));
    }
}
