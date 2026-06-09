//! `orcd` — the orc daemon binary.
//!
//! Boots from the environment (migrate → reconcile against the live tmux fleet → resume), brings up
//! the WS server, and keeps the agent fleet alive independent of any UI until the process is stopped.

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "orcd=info,orc_api=info".into()),
        )
        .init();

    let server = orcd::run_from_env().await?;
    // A machine-readable line so a harness can discover the bound address.
    println!("ORC_LISTENING {}", server.addr);
    tracing::info!("orcd listening on {}", server.addr);

    // Run until the process is stopped; the daemon outlives any UI client.
    std::future::pending::<()>().await;
    Ok(())
}
