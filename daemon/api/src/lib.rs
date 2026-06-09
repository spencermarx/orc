//! `orc-api` — the daemon's **WS/HTTP server**: the typed-envelope transport, multi-client fan-out
//! with independent per-client cursors, backpressure (bounded buffers + flow control), and the
//! localhost-only origin/token auth handshake.
//!
//! `api` depends on `store` and `engine` (`api → store → engine`) and serializes the `protocol`
//! wire types. Phase 0 §4 implements the envelope, resume cursor, idempotency, fan-out, and auth;
//! §6 wires it into the walking skeleton.
