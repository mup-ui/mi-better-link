//! Configuration, loaded from `mibl.toml` (v0: JSON-shaped subset via serde).

use serde::{Deserialize, Serialize};

use crate::consts;

/// Top-level configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// TCP port for dashboard + REST + signaling.
    pub port_tcp: u16,
    /// UDP port for PC -> headset video.
    pub port_video: u16,
    /// UDP port for headset -> PC broadcast.
    pub port_broadcast: u16,

    /// Machine name shown to the headset during pairing.
    pub server_name: String,

    /// Streaming defaults (headset can negotiate down, never up).
    pub stream: StreamSettings,

    /// User-added games beyond the automatic scan.
    pub custom_games: Vec<CustomGame>,
}

/// Streaming quality knobs — deliberately few ("3 modes, 5 sliders" rule).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StreamSettings {
    /// Target bitrate in Mbit/s.
    pub bitrate_mbps: u32,
    /// Render width (per eye).
    pub width: u32,
    /// Render height (per eye).
    pub height: u32,
    /// Refresh rate: 60 / 72 / 90 / 120.
    pub fps: u32,
    /// "h264" | "hevc" ("av1" once hardware backends land).
    pub codec: String,
    /// Preferred encoder: "auto" | "nvenc" | "amf" | "qsv" | "videotoolbox" | "software".
    pub encoder: String,
}

/// A manually registered game.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomGame {
    pub name: String,
    pub path: String,
    pub args: String,
    /// Whether launching this title should auto-start the stream.
    pub is_vr: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            port_tcp: consts::DEFAULT_PORT_TCP,
            port_video: consts::DEFAULT_PORT_VIDEO,
            port_broadcast: consts::DEFAULT_PORT_BROADCAST,
            server_name: "MI-PC".into(),
            stream: StreamSettings::default(),
            custom_games: Vec::new(),
        }
    }
}

impl Default for StreamSettings {
    fn default() -> Self {
        Self {
            bitrate_mbps: 150,
            width: 2432,
            height: 2448,
            fps: 90,
            codec: "h264".into(),
            encoder: "auto".into(),
        }
    }
}

impl Config {
    /// Load from a JSON string (v0 keeps the surface small; TOML shim comes later).
    pub fn parse(s: &str) -> anyhow::Result<Self> {
        Ok(serde_json::from_str(s)?)
    }

    /// Serialize for the dashboard settings endpoint.
    pub fn to_json(&self) -> anyhow::Result<String> {
        Ok(serde_json::to_string_pretty(self)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_partial_config_with_defaults() {
        let cfg = Config::parse(r#"{ "server_name": "Battlestation" }"#).unwrap();
        assert_eq!(cfg.server_name, "Battlestation");
        assert_eq!(cfg.stream.fps, 90);
        assert_eq!(cfg.port_tcp, 9420);
    }

    #[test]
    fn rejects_unknown_fields() {
        assert!(Config::parse(r#"{ "nonsense": true }"#).is_err());
    }
}
