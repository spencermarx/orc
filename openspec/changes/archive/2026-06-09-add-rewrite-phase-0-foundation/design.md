## Context

Phase 0 of the Orc greenfield rewrite. The authoritative architecture is
`v2-specs/_planning/orc-rewrite-high-level-plan.md` (v1.3), hardened by a 6-persona review board. This
change scaffolds the foundation only — the thin vertical slice + the harness — never the product
features (those are Phases 1–8). Constraints inherited from the plan and `CLAUDE.md`: strongest-possible
typing (discriminated unions, exhaustive matching, no stringly-typed blobs), classical/Detroit testing
with real collaborators, and a **full direct cutover** (no deprecated code/dirs/docs survive; delete in
the same change).

## Goals / Non-Goals

- **Goals:** a clean monorepo + toolchains; a single typed domain model that the wire is generated from;
  a drift-gated wire contract that lets backend + frontend proceed in parallel; the test harness +
  `fake-agent` standing *before* feature work; an e2e walking skeleton through every layer; the complete
  removal of the v1 system + a gate that keeps it gone.
- **Non-Goals:** the real agent-supervision logic (Phase 1), the state engine / projections / domain
  orchestration (Phases 2–3), any operator surface beyond the skeleton's single streamed pane (Phases
  4–5), mobile (Phases 4–7), packaging/distribution (Phase 8). No business logic — just the spine.

## Decisions

- **Backend = Rust** (tokio + axum + rusqlite + a thin tmux-control wrapper / portable-pty fallback +
  `ts-rs`). Settled with the user (ADR-010). Chosen on the typing mandate + PTY/process ergonomics, not
  on the discarded prior Rust code.
- **Domain model first, wire derived from it.** The single Rust domain model is the source of truth;
  `ts-rs` generates the TS wire types. A `git diff --exit-code` drift gate + round-trip + `never`-default
  tests enforce parity (ADR-011). This prevents freezing enums over an unmodeled domain.
- **Engine is a pure fold** `(state, event) → (state', commands)` with zero I/O; effects live only in the
  supervisor + api. Phase 0 ships the test scaffold for this shape (ADR-006).
- **tmux is the transport + process host**; agents run interactively (no `-p`). Phase 0 only needs the
  minimal launch + stream + reconcile to prove the skeleton; the full supervision contract is Phase 1.
- **Walking skeleton uses `fake-agent`, not a real harness** — deterministic, CI-safe, and the substrate
  for every later supervision test.
- **v1 spec retirement (confirmed — wholesale):** the 14 v1 capability specs (76 requirements) describe a
  system being deleted as a whole, so they are retired wholesale rather than via 76 `REMOVED` deltas. The
  retirement is modeled as a single `clean-slate-cutover` requirement + a `tasks.md` step that physically
  removes `openspec/specs/<v1 capabilities>` and the stale `add-worktree-setup-hook` change, enforced by
  the `no-v1-survivors` gate (which also asserts no v1 spec dir survives). Equivalent greenfield
  capabilities are ADDED in later phases as their code lands.
- **Cutover sequencing (confirmed — delete-first):** §1 of `tasks.md` deletes the entire v1 system
  *before* any new code is written. There is no stand-up-alongside period: the repo intentionally has no
  working Orc between the deletion and the green walking skeleton; v1 lives only in git history. The
  `no-v1-survivors` gate is therefore *enforcing* from the moment CI is set up (§2.4).
- **OpenSpec specs are the source of truth for decisions; ADRs are supplementary (confirmed).**
  Architectural decisions are represented canonically in the OpenSpec capability specs. A supplementary
  ADR register lives in a new `./docs/adr/` directory, where each record (ADR-001…ADR-014) is a titled,
  status-bearing stub that *links to* the authoritative spec rather than restating it as a competing
  source. ADRs add narrative/context; they never become a second source of truth.

## Risks / Trade-offs

- **Risk:** the domain model is authored before the deep Phase 1–3 work, so it may need revision. →
  *Mitigation:* keep it minimal-but-typed; the drift gate makes downstream churn cheap and visible; treat
  it as the contract, not the final schema.
- **Risk:** `ts-rs` codegen gaps for complex enums. → *Mitigation:* round-trip + `never`-default tests
  catch any gap; fall back to hand-reviewed generated output in CI.
- **Risk:** deleting the v1 tree removes the only working Orc until the rewrite lands. → *Accepted:* this
  is a direct-cutover rewrite by explicit user decision; the v1 system stays in git history.
- **Risk:** `fake-agent` not faithful enough to catch real-CLI bugs. → *Mitigation:* hold it to the
  real-CLI fidelity bar (alt-screen, bracketed-paste, ticking counters, permission menus, hang/crash/BEL,
  Claude hooks+JSONL); back it with a small gated real-`claude` smoke suite (Phase 1+).

## Migration Plan

Direct cutover — no migration. The v1 system is deleted in this change; there is no parallel run, no
dual-write, no compat flag. Rollback = git revert of the change (history preserves v1).

## Open Questions

All three Phase-0 review questions are resolved (user, 2026-06-09): v1 specs retired **wholesale**;
cutover is **delete-first**; **OpenSpec specs are the source of truth** with a supplementary ADR register
(all 14 seeded as linking stubs) under `./docs/adr/`. No open questions remain for this change; the next
decision point is the Phase 1 t-spec/proposal.
