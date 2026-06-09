// `@orc/protocol` — the generated TypeScript wire types.
//
// The contents of `bindings/` are generated from the Rust `orc-protocol` crate via `ts-rs` and are
// guarded by the wire-drift gate (`scripts/check-wire-drift.sh`). Never hand-edit them. This barrel
// re-exports the whole typed vocabulary so the app imports a single surface:
//
//   import type { ServerMessage, ClientMessage, Topic, Seq } from "@orc/protocol";

export type * from "./bindings/index";
