//! `orc-api` — the daemon's **WS/HTTP server**: the typed-envelope transport, multi-client fan-out
//! with independent per-client cursors, backpressure (bounded buffers + flow control), and the
//! localhost-only origin/token auth handshake.
//!
//! `api` depends on `store` and `engine` (`api → store → engine`) and serializes the `protocol`
//! wire types. Phase 0 §4 implements the reusable mechanisms below; §6 wires them into the
//! walking-skeleton WS server.

pub mod auth;
pub mod cursor;
pub mod hub;
pub mod idempotency;
pub mod server;

pub use auth::{bind_addr, AuthConfig, AuthError, BIND_ADDR};
pub use cursor::TopicLog;
pub use hub::{ClientId, Hub};
pub use idempotency::{Applied, IdempotencyRegistry};
pub use server::{serve, AgentHost, LaunchRequest, ReconciledAgent, RunningServer, ServeConfig};
