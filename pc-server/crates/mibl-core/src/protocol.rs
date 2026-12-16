//! Wire protocol messages (control channel) and UDP video fragment header.
//!
//! Spec: `docs/PROTOCOL.md`. Keep both sides in lock-step with the Kotlin client.

use serde::{Deserialize, Serialize};

use crate::consts::VIDEO_MAGIC;

/// Messages headset -> PC (control channel, JSON).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum ClientMsg {
    Hello {
        name: String,
        app: String,
        caps: ClientCaps,
    },
    Pair {
        pin: String,
    },
    ListGames,
    Launch {
        game: String,
    },
    SetMode {
        mode: String,
    },
    StartStream {
        w: u32,
        h: u32,
        fps: u32,
        codec: String,
        bitrate: u32,
    },
    Pause,
    Resume,
    Stop,
    /// Request retransmission of one fragment.
    Nack {
        frame: u32,
        frag: u16,
    },
}

/// Headset capabilities announced at hello.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientCaps {
    pub codecs: Vec<String>,
    pub max_w: u32,
    pub max_h: u32,
    pub max_fps: u32,
}

/// Messages PC -> headset (control channel, JSON).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum ServerMsg {
    Welcome {
        name: String,
        protocol: u32,
        session: String,
    },
    Paired,
    Games {
        items: Vec<GameInfo>,
    },
    StreamStarted {
        udp_port: u16,
        ssrc: u32,
    },
    Ok,
    Error {
        code: String,
        msg: String,
    },
}

/// A game card as seen by the headset / dashboard.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameInfo {
    pub id: String,
    pub name: String,
    pub src: String,
    pub vr: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

/// UDP video fragment header — 12 bytes, little-endian on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoHeader {
    pub magic: u32,
    pub frame_id: u32,
    pub frag_index: u16,
    pub frag_count: u16,
}

pub const VIDEO_HEADER_LEN: usize = 12;

impl VideoHeader {
    pub const fn new(frame_id: u32, frag_index: u16, frag_count: u16) -> Self {
        Self {
            magic: VIDEO_MAGIC,
            frame_id,
            frag_index,
            frag_count,
        }
    }

    /// Pack into the front of `buf` (which must have >= 12 writable bytes).
    pub fn pack_into(&self, buf: &mut [u8]) {
        buf[0..4].copy_from_slice(&self.magic.to_le_bytes());
        buf[4..8].copy_from_slice(&self.frame_id.to_le_bytes());
        buf[8..10].copy_from_slice(&self.frag_index.to_le_bytes());
        buf[10..12].copy_from_slice(&self.frag_count.to_le_bytes());
    }

    /// Unpack from the front of a received datagram. None if too short / bad magic.
    pub fn unpack(buf: &[u8]) -> Option<Self> {
        if buf.len() < VIDEO_HEADER_LEN {
            return None;
        }
        let magic = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
        if magic != VIDEO_MAGIC {
            return None;
        }
        Some(Self {
            magic,
            frame_id: u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]),
            frag_index: u16::from_le_bytes([buf[8], buf[9]]),
            frag_count: u16::from_le_bytes([buf[10], buf[11]]),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_roundtrips() {
        let h = VideoHeader::new(0xdead_beef, 7, 42);
        let mut buf = [0u8; 32];
        h.pack_into(&mut buf);
        assert_eq!(VideoHeader::unpack(&buf), Some(h));
    }

    #[test]
    fn rejects_short_or_bad_packets() {
        assert!(VideoHeader::unpack(&[0u8; 4]).is_none());
        let mut buf = [0u8; 12];
        VideoHeader::new(1, 0, 1).pack_into(&mut buf);
        buf[0] = 0xFF;
        assert!(VideoHeader::unpack(&buf).is_none());
    }

    #[test]
    fn serde_uses_tagged_t() {
        let m = ClientMsg::SetMode { mode: "pcvr".into() };
        let s = serde_json::to_string(&m).unwrap();
        assert_eq!(s, r#"{"t":"set_mode","mode":"pcvr"}"#);
        let back: ClientMsg = serde_json::from_str(&s).unwrap();
        assert!(matches!(back, ClientMsg::SetMode { mode } if mode == "pcvr"));
    }
}
