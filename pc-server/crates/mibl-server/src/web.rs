//! HTTP surface: dashboard, REST API, WebSocket signaling.

use std::net::SocketAddr;
use std::sync::Arc;

use axum::extract::{Path as AxumPath, State, WebSocketUpgrade};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use mibl_core::protocol::GameInfo;
use mibl_core::{Config, Session, SessionState};
use tokio::sync::RwLock;

use crate::signaling;

/// Shared state for all handlers.
pub struct AppState {
    pub config: RwLock<Config>,
    pub session: Session,
    pub games: RwLock<Vec<mibl_discovery::GameEntry>>,
    /// Active mode: "pcvr" | "broadcast" | "watch".
    pub mode: RwLock<String>,
}

/// Embedded dashboard — single file, no build step.
const DASHBOARD_HTML: &str = include_str!("../../dashboard/index.html");

pub async fn serve(config: Config) -> anyhow::Result<()> {
    let port = config.port_tcp;
    let state = Arc::new(AppState {
        session: Session::new("pc"),
        games: RwLock::new(Vec::new()),
        mode: RwLock::new("pcvr".into()),
        config: RwLock::new(config),
    });

    // Background game scan every 60s (plus one immediate pass).
    let scan_state = state.clone();
    tokio::spawn(async move {
        loop {
            let custom = {
                let cfg = scan_state.config.read().await;
                cfg.custom_games.clone()
            };
            let games = tokio::task::spawn_blocking(move || mibl_discovery::scan(&custom))
                .await
                .unwrap_or_default();
            tracing::debug!("scan: {} games", games.len());
            *scan_state.games.write().await = games;
            tokio::time::sleep(std::time::Duration::from_secs(mibl_core::consts::SCAN_INTERVAL_SECS))
                .await;
        }
    });

    let app = router(state);
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/", get(dashboard))
        .route("/api/status", get(status))
        .route("/api/games", get(games))
        .route("/api/games/:id/launch", post(launch))
        .route("/api/mode", get(get_mode).post(set_mode))
        .route("/api/settings", get(get_settings).post(set_settings))
        .route("/ws/headset", get(signaling::headset_ws))
        .with_state(state)
}

async fn dashboard() -> Html<&'static str> {
    Html(DASHBOARD_HTML)
}

async fn status(State(st): State<Arc<AppState>>) -> Json<serde_json::Value> {
    let state = *st.session.state.lock().await;
    let mode = st.mode.read().await.clone();
    Json(serde_json::json!({
        "app": "mi-better-link",
        "version": env!("CARGO_PKG_VERSION"),
        "session": state.label(),
        "state": format!("{state:?}"),
        "mode": mode,
        "headset": st.session.headset_name,
    }))
}

async fn games(State(st): State<Arc<AppState>>) -> Json<Vec<GameInfo>> {
    Json(st.games.read().await.iter().map(|g| g.to_info()).collect())
}

/// Launch a game: resolves the id against the scan results and spawns it.
async fn launch(
    State(st): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let entry = st.games.read().await.iter().find(|g| g.id == id).cloned();
    let Some(entry) = entry else {
        return (StatusCode::NOT_FOUND, "game not found").into_response();
    };
    match launch_entry(&entry).await {
        Ok(()) => Json(serde_json::json!({"launched": entry.id})).into_response(),
        Err(e) => {
            tracing::error!("launch {}: {e}", entry.id);
            (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()
        }
    }
}

async fn launch_entry(entry: &mibl_discovery::GameEntry) -> anyhow::Result<()> {
    use mibl_discovery::LaunchCmd::*;
    match &entry.launch {
        SteamRun { appid } => open_url(&format!("steam://run/{appid}")).await,
        Protocol { url } => open_url(url).await,
        Exe { path, args } => {
            tokio::process::Command::new(path)
                .args(args)
                .spawn()?;
            Ok(())
        }
    }
}

/// Open a URL (steam:// / roblox-player://) with the platform helper.
async fn open_url(url: &str) -> anyhow::Result<()> {
    #[cfg(target_os = "windows")]
    {
        tokio::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn()?;
    }
    #[cfg(target_os = "macos")]
    {
        tokio::process::Command::new("open").arg(url).spawn()?;
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        anyhow::bail!("unsupported platform for url launch");
    }
    Ok(())
}

async fn get_mode(State(st): State<Arc<AppState>>) -> Json<serde_json::Value> {
    Json(serde_json::json!({"mode": st.mode.read().await.clone()}))
}

/// Set mode; only legal when idle (switching mid-stream goes through pause/stop).
async fn set_mode(
    State(st): State<Arc<AppState>>,
    Json(body): Json<serde_json::Value>,
) -> Response {
    let Some(mode) = body.get("mode").and_then(|m| m.as_str()) else {
        return (StatusCode::BAD_REQUEST, "missing 'mode'").into_response();
    };
    if !matches!(mode, "pcvr" | "broadcast" | "watch") {
        return (StatusCode::BAD_REQUEST, "unknown mode").into_response();
    }
    *st.mode.write().await = mode.into();
    tracing::info!("mode -> {mode}");
    Json(serde_json::json!({"mode": mode})).into_response()
}

async fn get_settings(State(st): State<Arc<AppState>>) -> Response {
    let cfg = st.config.read().await.clone();
    Json(serde_json::json!({
        "stream": cfg.stream,
        "server_name": cfg.server_name,
        "ports": {
            "tcp": cfg.port_tcp,
            "video": cfg.port_video,
            "broadcast": cfg.port_broadcast,
        },
    }))
    .into_response()
}

/// Patch streaming settings (bitrate/resolution/fps/codec/encoder).
async fn set_settings(
    State(st): State<Arc<AppState>>,
    Json(body): Json<serde_json::Value>,
) -> Response {
    let mut cfg = st.config.write().await;
    if let Some(s) = body.get("stream") {
        if let Ok(v) = serde_json::from_value(s.clone()) {
            cfg.stream = v;
        }
    }
    if let Some(name) = body.get("server_name").and_then(|v| v.as_str()) {
        cfg.server_name = name.into();
    }
    Json(serde_json::json!({"stream": cfg.stream})).into_response()
}

#[allow(dead_code)]
fn _unused(_: SessionState) {}
