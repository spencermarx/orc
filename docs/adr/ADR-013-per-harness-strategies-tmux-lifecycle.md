# ADR-013: Per-harness state strategies + tmux lifecycle/reaper

- **Status:** Accepted (decided in Phase 0; **realized in Phase 1**)
- **Source of truth:** [`harness-adapters` spec](../../openspec/specs/harness-adapters/spec.md)
- **Related specs:** [`agent-supervision`](../../openspec/specs/agent-supervision/spec.md),
  [`agent-observation`](../../openspec/specs/agent-observation/spec.md),
  [`agent-write-path`](../../openspec/specs/agent-write-path/spec.md)
- **Supplements:** [high-level plan §7](../../v2-specs/_planning/orc-rewrite-high-level-plan.md)

## Context
No session may ever be silently hung, zombie, stalled, orphaned, or unanswered — the product's reason
to exist.

## Decision
Each harness is driven through **one orchestration-shaped adapter trait** (spawn argv, observation
source, ready/awaiting/working signatures, permission grammar, cost source) — defined by what
orchestration needs, not any one harness's surface. A typed **tmux pane lifecycle** with a
watchdog/heartbeat + an orphan/zombie reaper keeps every process in a known state. The signatures and
permission grammar are **recorded from the real CLI** (cassettes) and replayed by `fake-agent`, held
to one uniform bar with a gated real-CLI verification lane; a harness whose CLI cannot be recorded is
**not yet supported**, never hand-stubbed (see the per-harness fidelity matrix in
[`docs/fidelity-matrix.md`](../fidelity-matrix.md)). Phase 1 makes this provable: `fake-agent` induces
each failure mode in real tmux and tests detect + resolve/escalate each.

## Realization (live execution path)
[`complete-live-execution-path`](../../openspec/changes/archive/2026-06-11-complete-live-execution-path/proposal.md) wired the launch carrier end to end per harness: the
typed `PersonaRef` selector resolves `{project}/.orc/{stem}.md` > `personas/{stem}.md` and is
injected **additively** via each harness's system-prompt flag (the `fake` adapter carries it at the
claude-profile fidelity bar, so injection is pane-observable), the bead's **recorded** worktree is
the spawn cwd, and the launch-knob carrier awaits config-resolution. The write path's readiness gate
became **affirmative** (turn-complete or awaiting-input): a just-spawned pane that has not yet drawn
its prompt is mid-startup, not ready — a paste landing before the CLI's alt-screen init was
wiped/unread.

## Realization (domain signals + config resolution — M1)
The adapter gained the **domain-signal substrate** and the **resolved launch knobs**. Domain
signals ([`agent-domain-signals`](../../openspec/specs/agent-domain-signals/spec.md)): the marker
mechanism was **spike-recorded from the real Claude CLI** (a persona-instructed append of the typed
JSON marker to the supervisor-owned signals file; both verdict arms committed in `claude.json`'s
`structured.domain_signals`, re-verified by the LLM-turn-gated `ORC_REAL_DOMAIN_SIGNALS` lane); a
harness whose argv cannot carry the signals path natively receives it as a system-prompt addendum
at launch. Config resolution ([`config-resolution`](../../openspec/specs/config-resolution/spec.md)):
the launch carrier's knobs are seeded from each project's resolved `LaunchConfig` — the adapter
maps the YOLO posture onto its **recorded per-harness auto-accept flags** (overridable via
`yolo_flags`), appends `agent_flags` with the interactive invariant enforced structurally (a
headless flag is dropped, never emitted), and a respawn preserves its project's knobs.

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
