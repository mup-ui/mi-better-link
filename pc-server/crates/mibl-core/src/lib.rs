//! mibl-core — shared types for Mi Better Link.
//!
//! Configuration, wire-protocol messages and the session state machine.
//! No I/O lives here; platform crates embed these types.

pub mod config;
pub mod protocol;
pub mod session;

pub use config::Config;
pub use session::{Session, SessionState};

/// App-wide constants (ports, protocol version).
pub mod consts {
    /// Wire protocol version. Bump on breaking change.
    pub const PROTOCOL_VERSION: u32 = 0;

    /// Dashboard / REST / signaling port (TCP).
    pub const DEFAULT_PORT_TCP: u16 = 9420;
    /// PC -> headset video port (UDP).
    pub const DEFAULT_PORT_VIDEO: u16 = 9421;
    /// Headset -> PC broadcast port (UDP).
    pub const DEFAULT_PORT_BROADCAST: u16 = 9422;

    /// Magic bytes starting every UDP video fragment ("MIBL").
    pub const VIDEO_MAGIC: u32 = 0x4D49_424C;

    /// mDNS service type advertised by the PC and browsed by the headset.
    pub const MDNS_SERVICE: &str = "_mibl._tcp.local.";

    /// Default game-scan interval in seconds.
    pub const SCAN_INTERVAL_SECS: u64 = 60;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn magic_spells_mibl() {
        assert_eq!(consts::VIDEO_MAGIC, u32::from_be_bytes(*b"MIBL"));
    }

    #[test]
    fn defaults_match_docs() {
        assert_eq!(consts::DEFAULT_PORT_TCP, 9420);
        assert_eq!(consts::DEFAULT_PORT_VIDEO, 9421);
        assert_eq!(consts::DEFAULT_PORT_BROADCAST, 9422);
    }
}
