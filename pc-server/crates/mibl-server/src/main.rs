//! mibl-server — the PC app binary.
//!
//! Serves the dashboard + REST API + headset signaling on one TCP port,
//! runs the game scan in the background, and owns the session.

mod signaling;
mod web;

use anyhow::Result;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,mibl=debug".into()),
        )
        .init();

    let config = mibl_core::Config::parse(&std::fs::read_to_string("mibl.toml").unwrap_or_default())
        .unwrap_or_default();

    tracing::info!(
        "Mi Better Link v{} — dashboard on http://localhost:{}",
        env!("CARGO_PKG_VERSION"),
        config.port_tcp
    );

    web::serve(config).await
}
