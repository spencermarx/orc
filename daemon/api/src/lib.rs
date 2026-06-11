//! `orc-api` — the daemon's **WS/HTTP server**: the typed-envelope transport, multi-client fan-out
//! with independent per-client cursors, backpressure (bounded buffers + flow control), and the
//! localhost-only origin/token auth handshake.
//!
//! `api` depends on `store` and `engine` (`api → store → engine`) and serializes the `protocol`
//! wire types. Phase 2 retired the walking-skeleton in-memory topic log + idempotency registry: the
//! durable `activity_log` in `orc-store` is now the source of sequence + history, and command
//! idempotency is a committed table reached through the store's transactional command seam.

pub mod auth;
pub mod config;
pub mod hub;
pub mod server;

pub use auth::{bind_addr, AuthConfig, AuthError, BIND_ADDR};
pub use config::{
    resolve as resolve_config, BoardMember, BudgetConfig, ConfigError, LaunchConfig,
    ResolvedConfig, RoutedHooks,
};
pub use hub::{ClientId, Hub};
pub use server::{
    serve, AgentHost, LaunchKnobs, LaunchRequest, ReconciledAgent, RunningServer, ServeConfig,
};
