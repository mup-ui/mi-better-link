//! Session state machine for a paired headset connection.

use std::sync::Arc;

use tokio::sync::Mutex;

/// Lifecycle: Idle -> Pairing -> Handshake -> Streaming -> Paused -> Closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    Idle,
    Pairing,
    Handshake,
    Streaming,
    Paused,
    Closed,
}

impl SessionState {
    /// True if `next` is a legal transition from `self`.
    pub fn can_transition(self, next: SessionState) -> bool {
        use SessionState::*;
        matches!(
            (self, next),
            (Idle, Pairing)
                | (Pairing, Handshake)
                | (Pairing, Closed)
                | (Handshake, Streaming)
                | (Handshake, Closed)
                | (Streaming, Paused)
                | (Streaming, Closed)
                | (Paused, Streaming)
                | (Paused, Closed)
                | (Closed, Idle)
        )
    }

    /// Dashboard-friendly label.
    pub fn label(self) -> &'static str {
        match self {
            SessionState::Idle => "Waiting for headset",
            SessionState::Pairing => "Pairing…",
            SessionState::Handshake => "Handshaking…",
            SessionState::Streaming => "Streaming",
            SessionState::Paused => "Paused",
            SessionState::Closed => "Disconnected",
        }
    }
}

/// One headset connection. Cheap to clone via `Arc`.
#[derive(Debug)]
pub struct Session {
    pub headset_name: String,
    pub state: Mutex<SessionState>,
}

impl Session {
    pub fn new(headset_name: impl Into<String>) -> Arc<Self> {
        Arc::new(Self {
            headset_name: headset_name.into(),
            state: Mutex::new(SessionState::Idle),
        })
    }

    /// Transition, or fail loudly on an illegal move (protocol bugs should be visible).
    pub async fn goto(&self, next: SessionState) -> anyhow::Result<()> {
        let mut st = self.state.lock().await;
        if !st.can_transition(next) {
            anyhow::bail!("illegal session transition {:?} -> {:?}", *st, next);
        }
        *st = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn happy_path_transitions() {
        let s = Session::new("Quest 3");
        s.goto(SessionState::Pairing).await.unwrap();
        s.goto(SessionState::Handshake).await.unwrap();
        s.goto(SessionState::Streaming).await.unwrap();
        s.goto(SessionState::Paused).await.unwrap();
        s.goto(SessionState::Closed).await.unwrap();
    }

    #[tokio::test]
    async fn rejects_illegal_jump() {
        let s = Session::new("Quest 3");
        assert!(s.goto(SessionState::Streaming).await.is_err());
    }
}
