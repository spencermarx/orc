//! `orcd` — the orc daemon binary.
//!
//! Boot sequence: migrate → reconcile against the live tmux fleet → resume, then bring up the WS
//! server and supervise the agent fleet. The Phase 0 walking skeleton (§6) implements the thin
//! end-to-end slice; this entry point is fleshed out there.

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "orcd=info,orc_api=info,orc_supervisor=info".into()),
        )
        .init();

    tracing::info!("orcd starting (Phase 0 skeleton)");
    Ok(())
}
