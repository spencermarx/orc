#!/usr/bin/env bash
# wire-drift gate (ADR-011, wire-protocol spec).
#
# Regenerates the TypeScript wire bindings from the Rust `orc-protocol` source of truth and fails
# if the regenerated output differs from the committed `protocol/bindings/`. The domain model is the
# single source of truth; the wire can never be hand-authored independently of it.
#
# No-op until the protocol bindings exist (Phase 0 §4 wires this to enforcing). Portable bash 3.2+.
set -euo pipefail
cd "$(cd "$(dirname "$0")/.." && pwd)"

if [ ! -d "protocol/bindings" ]; then
  echo "wire-drift: no-op — protocol/bindings/ not yet generated (enforcing once §4 lands)."
  exit 0
fi

echo "wire-drift: regenerating TypeScript bindings from the Rust source of truth…"
# The generator is a test in the orc-protocol crate that writes protocol/bindings/*.ts via ts-rs.
cargo test -p orc-protocol --quiet export_bindings

if ! git diff --quiet -- protocol/bindings; then
  echo "wire-drift: FAILED — generated TypeScript differs from the committed protocol/bindings/:"
  git --no-pager diff --stat -- protocol/bindings
  echo "Regenerate with: cargo test -p orc-protocol export_bindings  (then commit protocol/bindings/)."
  exit 1
fi
echo "wire-drift: OK — committed bindings match the Rust source of truth."
