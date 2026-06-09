# Migration Changelog

Migration guide for the Orc daemon + web app. Each version section contains everything an operator needs
to move a local install forward — **SQLite schema migrations**, **wire-protocol changes**, and any new
prerequisites or operational steps. The daemon applies schema migrations automatically on boot (migrate →
reconcile → resume); this log explains semantic changes that need human awareness.

<!-- ENTRY FORMAT — for AI assistants editing this file:

Update this file whenever a change: alters the SQLite schema (write model or read projections), changes
the wire protocol in a backward-incompatible way, changes daemon operational behavior, or adds a
prerequisite.

Entry types (in order within each version):

1. SCHEMA MIGRATIONS (applied automatically on daemon boot):
   ### `<table/column>` — Additive | Backfilled | Destructive
   **What changed / Why / Auto-applied step / Power-loss & rollback notes**
   - Additive  = new nullable column / new table → forward-only, no data transform.
   - Backfilled = new column populated from existing rows in the same migration transaction.
   - Destructive = drops/renames; call out irreversibility and the boot integrity-check behavior.

2. WIRE-PROTOCOL CHANGES (regenerated from the domain model via ts-rs):
   ### `<Command|Query|Event>` — Compatible | Breaking
   **What changed / Why / Client impact / Resume-cursor or idempotency implications**

3. OPERATIONAL CHANGES:
   ### <area> — Brief description
   **What changed / Why / Action required (if any)**

Always include "Why", concrete before/after, default behavior, and the rollback story (git revert of the
change; the daemon preserves prior state in git history and the activity/outbox log). The domain model is
the single source of truth — never describe a wire type that is not generated from it. -->

---

## Phase 0 — Foundation baseline

The greenfield rewrite begins here. This is a **direct cutover** from the original bash CLI + tmux-pane
TUI: that system is removed wholesale and lives only in git history. There is no migration path from the
v1 file-based state (`.worker-status`/`.worker-feedback`) or the Beads/Dolt work-tracking store — the new
daemon stores all state in SQLite from a clean slate.

### Operational baseline

- The daemon boot sequence is **migrate → reconcile against the live tmux fleet → resume**. Agent identity
  is rebuilt from durable pane metadata (`@orc_*` options + the activity log), not from in-memory process
  state, so a daemon restart re-discovers running agents exactly once.
- State lives in a single SQLite file (WAL mode) per workspace, with multi-project isolation via a
  `project_id` foreign key (not file-per-project).
- The wire protocol is generated from the Rust domain model and guarded by a drift gate; clients reconnect
  using a per-topic monotonic sequence number as a resume cursor.

No schema or wire migrations precede this baseline. Subsequent phases append their migrations below.
