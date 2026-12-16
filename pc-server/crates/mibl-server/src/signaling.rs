//! Headset signaling: WebSocket endpoint for pairing + session lifecycle.
//!
//! Message spec: docs/PROTOCOL.md. This is the control plane; the video plane
//! (UDP fragments) starts once `StartStream` is accepted (engine hooks land in v0.2).

use std::sync::Arc;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::response::Response;
use mibl_core::protocol::{ClientMsg, ServerMsg};
use mibl_core::{SessionState, consts};

use crate::web::AppState;

pub async fn headset_ws(
    State(st): State<Arc<AppState>>,
    ws: WebSocketUpgrade,
) -> Response {
    ws.on_upgrade(|socket| handle_socket(socket, st))
}

async fn handle_socket(mut socket: WebSocket, st: Arc<AppState>) {
    tracing::info!("headset connected, waiting for hello");
    let mut session_name = String::from("headset");

    while let Some(Ok(msg)) = socket.recv().await {
        let text = match msg {
            Message::Text(t) => t,
            Message::Close(_) => break,
            _ => continue,
        };

        let client: ClientMsg = match serde_json::from_str(&text) {
            Ok(c) => c,
            Err(e) => {
                let _ = send(&mut socket, ServerMsg::Error {
                    code: "BAD_MESSAGE".into(),
                    msg: e.to_string(),
                }).await;
                continue;
            }
        };

        let reply = handle_msg(client, &st, &mut session_name).await;
        if send(&mut socket, reply).await.is_err() {
            break;
        }
    }

    tracing::info!("headset disconnected");
    let _ = st.session.goto(SessionState::Idle).await;
}

async fn send(socket: &mut WebSocket, msg: ServerMsg) -> anyhow::Result<()> {
    let text = serde_json::to_string(&msg)?;
    socket.send(Message::Text(text)).await?;
    Ok(())
}

async fn handle_msg(
    msg: ClientMsg,
    st: &Arc<AppState>,
    session_name: &mut String,
) -> ServerMsg {
    match msg {
        ClientMsg::Hello { name, caps, .. } => {
            tracing::info!("hello from {name} (caps: {})", caps.codecs.join(","));
            *session_name = name.clone();
            *st.session.state.lock().await = SessionState::Pairing;
            // MVP: pairings on a trusted LAN are auto-accepted; pin flow stays
            // available in the protocol for locked-down networks.
            let session = format!("{:x}", std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0));
            ServerMsg::Welcome {
                name: st.config.read().await.server_name.clone(),
                protocol: consts::PROTOCOL_VERSION,
                session,
            }
        }
        ClientMsg::Pair { pin } => {
            if pin.len() == 6 {
                let _ = st.session.goto(SessionState::Handshake).await;
                ServerMsg::Paired
            } else {
                ServerMsg::Error { code: "BAD_PIN".into(), msg: "pin must be 6 digits".into() }
            }
        }
        ClientMsg::ListGames => {
            let items = st.games.read().await.iter().map(|g| g.to_info()).collect();
            ServerMsg::Games { items }
        }
        ClientMsg::Launch { game } => {
            let found = st.games.read().await.iter().any(|g| g.id == game);
            if found {
                ServerMsg::Ok
            } else {
                ServerMsg::Error { code: "GAME_NOT_FOUND".into(), msg: game }
            }
        }
        ClientMsg::SetMode { mode } => {
            if matches!(mode.as_str(), "pcvr" | "broadcast" | "watch") {
                *st.mode.write().await = mode;
                ServerMsg::Ok
            } else {
                ServerMsg::Error { code: "BAD_MODE".into(), msg: mode }
            }
        }
        ClientMsg::StartStream { w, h, fps, codec, .. } => {
            let cfg = st.config.read().await;
            // Clamp the request to configured ceiling.
            let ok_w = w <= cfg.stream.width;
            let ok_h = h <= cfg.stream.height;
            let ok_fps = fps <= cfg.stream.fps;
            if !(ok_w && ok_h && ok_fps) {
                return ServerMsg::Error {
                    code: "CAPS_EXCEEDED".into(),
                    msg: "requested stream above configured maximum".into(),
                };
            }
            if !matches!(codec.as_str(), "h264" | "hevc") {
                return ServerMsg::Error { code: "BAD_CODEC".into(), msg: codec };
            }
            drop(cfg);
            let _ = st.session.goto(SessionState::Streaming).await;
            tracing::info!("stream start {w}x{h}@{fps} {codec}");
            ServerMsg::StreamStarted {
                udp_port: st.config.read().await.port_video,
                ssrc: 0x4D49_424C, // "MIBL"
            }
        }
        ClientMsg::Pause => {
            let _ = st.session.goto(SessionState::Paused).await;
            ServerMsg::Ok
        }
        ClientMsg::Resume => {
            let _ = st.session.goto(SessionState::Streaming).await;
            ServerMsg::Ok
        }
        ClientMsg::Stop => {
            let _ = st.session.goto(SessionState::Closed).await;
            ServerMsg::Ok
        }
        ClientMsg::Nack { .. } => {
            // v0.2: feed the retransmit queue of the UDP sender.
            ServerMsg::Ok
        }
    }
}
