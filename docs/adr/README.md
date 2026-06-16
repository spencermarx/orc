# Architecture Decision Records

**OpenSpec capability specs are the canonical decision record (the single source of truth).** This
register is *supplementary*: each ADR is a titled, status-bearing stub that adds narrative/context
and **links to** the authoritative spec(s) encoding the decision — it never restates them as a
competing source.

| ADR | Title | Status | Source of truth |
|-----|-------|--------|-----------------|
| [001](ADR-001-cqrs-lite-vs-event-sourcing.md) | CQRS-lite vs full event sourcing | **Accepted** | `state-store`/`command-seam`/`read-projections` (Phase 2; record-authoritative provision in the live execution path) |
| [002](ADR-002-work-tracking-sqlite-vs-dolt.md) | Work-tracking in SQLite vs Dolt | **Accepted** | `work-tracking` (Phase 2; the done definition live since the live execution path) |
| [003](ADR-003-conditions-as-data.md) | Conditions as data-driven descriptors | **Accepted** | `domain-model`; **gates-as-data** (M2); extended by 3b (`GateKind::Plan`) + 3c (typed `ConditionCause`) |
| [004](ADR-004-parametric-supervised-worker.md) | Parametric supervised-worker protocol | **Accepted** | `domain-model` → `lifecycle-engine` (Phase 3a, both tiers); production half in `agent-domain-signals` (M1) |
| [005](ADR-005-lifecycle-phases-as-data.md) | Lifecycle phases as data | **Accepted** | `domain-model` → `lifecycle-engine` (Phase 3a, generic rail) |
| [006](ADR-006-liveness-facts-vs-health-policy.md) | Supervision liveness-facts vs engine health-policy | **Accepted** | `agent-test-harness` |
| [007](ADR-007-cost-bounded-context.md) | Cost as a bounded context | **Accepted** | `cost` + `dispatch` (Phase 3c — realized: the `Run→…→Workspace` rollup + budget-pause-as-condition) |
| [008](ADR-008-anti-slop-typed-primitives.md) | Anti-slop as enforceable typed primitives | **Accepted** | `frontend-architecture-enforcement` (Phase 4 ch.1 — lint tier + cva vocab live, CI-gated; typed-primitive/visual-regression components extend in ch.3) |
| [009](ADR-009-shared-core-two-shells.md) | Shared core + two responsive shells | Proposed | shell (Phase 4 ch.4) |
| [010](ADR-010-backend-language-rust.md) | Backend language = Rust | **Accepted** | `workspace-foundation` |
| [011](ADR-011-wire-resume-monotonic-sequence.md) | Wire reconnect/resume + monotonic sequence | **Accepted** | `wire-protocol` (per-`(project, topic)` end to end; client half — the gateway fold/gap-detection/`Resync`/resume — realized Phase 4 ch.2 in `frontend-gateway`) |
| [012](ADR-012-layered-react-storybook-first.md) | Layered React + Storybook-first | **Accepted** | `frontend-architecture-enforcement` (Phase 4 ch.1 boundaries; ch.2 `frontend-domain`+`frontend-gateway`; ch.3a `frontend-view-primitives` — Storybook-first + visual-regression; hooks in 3b) |
| [013](ADR-013-per-harness-strategies-tmux-lifecycle.md) | Per-harness state strategies + tmux lifecycle | **Accepted** | `agent-test-harness` |
| [014](ADR-014-direct-cutover-no-v1-survivors.md) | Direct-cutover + no-v1-survivors gate | **Accepted** | `clean-slate-cutover` |
| [015](ADR-015-co-planning-board-state-machine.md) | The co-planning Architecture Board state machine | **Accepted** | `co-planning-board` (Phase 3b) |
| [016](ADR-016-two-tier-design-tokens.md) | Two-tier dark-only design tokens (structural green-discipline) | **Accepted** | `design-tokens` (Phase 4 ch.1 — hand-port, parity-gated; light theme Phase 8) |
| [017](ADR-017-gateway-framework-agnostic-observable.md) | Gateway as a framework-agnostic observable (the WS→hook seam) | **Accepted** | `frontend-gateway` (Phase 4 ch.2 — headless `subscribe`/`getSnapshot` over the pure fold; its "TanStack/Zustand in ch.3 hooks" forward claim is **superseded by ADR-019**) |
| [018](ADR-018-typography-roles-text-primitive.md) | Centralized typography — `@theme` type-role tokens + a `Text` primitive | **Accepted** | `frontend-view-primitives` + `design-tokens` (Phase 4 ch.3a — paired `--text-*` roles, `cn()` font-size registration, the `Text` role primitive) |
| [019](ADR-019-tanstack-cut-usesyncexternalstore-bridge.md) | TanStack/Zustand cut — the gateway is the store; `useSyncExternalStore` is the bridge | **Accepted** | `frontend-hooks-bridge` + `frontend-stream-parser` (Phase 4 ch.3b — the React binding layer + the hooks-owned ANSI parser; zero new runtime deps) |
| [020](ADR-020-hand-rolled-deterministic-dag-layout.md) | Hand-rolled deterministic DAG layout (hooks-owned pure module) — buy nothing | **Accepted** | `frontend-dependency-graph` (Phase 4 ch.3c — longest-path + centerline-mirror + bezier, golden-snapshot-deterministic; the join-skew contract; zero new deps) |

Phase 0 has flipped ADR-006, ADR-010, ADR-011, ADR-013, and ADR-014 from *Proposed* to **Accepted** —
their specs are implemented and verified (see the change `tasks.md` §7). Phase 2 accepted ADR-001 and
ADR-002; Phase 3a accepted ADR-004 and ADR-005. Phase 4 change 3a accepted **ADR-012** (the render/logic
seam + Storybook-first proven by the view primitives) and added **ADR-018** (centralized typography). The archived
[`complete-live-execution-path`](../../openspec/changes/archive/2026-06-11-complete-live-execution-path/proposal.md)
change **realized ADR-001/002/004/005/013 on the live path** — real tmux spawns through one launch
path, real git provisioning with the record-authoritative bead identity, and the additive persona at
launch (each ADR carries its realization note).

The archived **M1-closure pair** —
[`wire-agent-domain-signals`](../../openspec/changes/archive/2026-06-11-wire-agent-domain-signals/proposal.md)
and
[`add-config-resolution`](../../openspec/changes/archive/2026-06-11-add-config-resolution/proposal.md)
— landed the two new capabilities
([`agent-domain-signals`](../../openspec/specs/agent-domain-signals/spec.md),
[`config-resolution`](../../openspec/specs/config-resolution/spec.md)) and closed **M1**: the
headless golden path (`CreateProject → … → reviewer verdict → ff-merge → GOAL_COMPLETE`) runs green
on real tmux + git, driven end to end by a real YOLO `.orc/config` (realization notes on
ADR-004/006/007/013).

The **M2 → continuity pair** closed the reliability gaps a post-M1 re-audit found.
[`add-goal-review-gate`](../../openspec/specs/approval-and-safety/spec.md) made `GOAL_REVIEW` a
blocking involve gate and turned **gates into durable data** (realizing the conditions-as-data
discipline of **ADR-003** for gates), and bound the previously-dead goal-tier review verdict to an
authoritative round (**ADR-001** authoritative columns). [`add-restart-and-resume-
continuity`](../../openspec/specs/daemon-resilience/spec.md) made a mid-goal daemon restart continue
the goal — the boot slot **hydrates** the orchestration fold from the durable record + reconciles it
with the live fleet before any signal is consumed (realization note on **ADR-006**), and completed the
per-`(project, topic)` WS resume end to end (**ADR-011**). Definition of done: the orchestrator
survives a mid-goal restart with nothing stranded and nothing double-applied.

**Phase 4 (frontend) opened** with the archived
[`add-design-system-foundation`](../../openspec/changes/archive/2026-06-15-add-design-system-foundation/proposal.md)
change (change 1 of 4: tokens + enforcement → Domain+gateways → primitives+Storybook → shell). It
landed two new capabilities ([`design-tokens`](../../openspec/specs/design-tokens/spec.md),
[`frontend-architecture-enforcement`](../../openspec/specs/frontend-architecture-enforcement/spec.md)),
**accepting ADR-016** (two-tier hand-ported dark-only `@theme`, parity-gated; light → Phase 8) and
**ADR-008** (anti-slop's lint tier + `cva` vocabulary seed are CI-live; typed-primitive/visual-regression
components extend in change 3), and **seeded ADR-012** (the four-layer `dependency-cruiser` boundaries
are live and fixture-proven — Storybook-first verification follows with the primitives, so it stays
*Proposed*). The full deferral ledger lives in
[`docs/frontend/anti-slop-register.md`](../frontend/anti-slop-register.md).

**Phase 4 change 2 (the headless half)** — the archived
[`add-frontend-domain-and-gateway`](../../openspec/changes/archive/2026-06-15-add-frontend-domain-and-gateway/proposal.md)
change landed two new capabilities ([`frontend-domain`](../../openspec/specs/frontend-domain/spec.md),
[`frontend-gateway`](../../openspec/specs/frontend-gateway/spec.md)): the pure-TS Domain layer (total
functions over the closed wire enums, each exhaustive so a new variant is a compile error; treatments are
generated `ColorRole` tokens drift-gated against `@theme`) and the anti-corruption gateway (the real WS
transport, the pure Snapshot/Delta fold with `Seq` gap-detection + `Resync` + the per-run `AwaitingKind`
fold + the `caused_by` → War-Log projection, exposed as a framework-agnostic observable). It **accepts the
new ADR-017** (gateway = headless observable; TanStack/Zustand only in change-3 hooks), **populates the
ADR-012 domain+gateway layers** (still *Proposed* pending Storybook), and **realizes the client half of
ADR-011** (the gateway is now the wire-resume consumer). The Phase-0 `ws-client.ts`/`useDaemon.ts` were
deleted in a direct cutover; the walking-skeleton e2e now proves the real gateway transport.

**Phase 4 change 3b (the React binding layer)** — the
[`add-frontend-hooks-and-stream`](../../openspec/changes/archive/) change landed two new capabilities
([`frontend-hooks-bridge`](../../openspec/specs/frontend-hooks-bridge/spec.md),
[`frontend-stream-parser`](../../openspec/specs/frontend-stream-parser/spec.md)): the `hooks/` layer that
bridges the gateway observable into React via `useSyncExternalStore` + view-model selector hooks
(`useProjection`/`useTopic`/`useConnection`/`useCommand` + `useAgentStream`/`useComposerState`/
`useDockSource`/`useWarLog`/`useInbox`/`useBeadCard`), a hand-rolled hooks-owned pure-TS ANSI/alt-screen
parser feeding the props-only `TerminalStream`, and the first live-data molecule — the props-only bead
mini-terminal `BeadCard` (no fifth `features/` layer). It **accepts the new ADR-019** (TanStack Query and
Zustand are **cut**: the gateway already IS the store + fan-out + reconnect-resume; the hooks bridge via
`useSyncExternalStore`, zero new runtime deps), **superseding ADR-017's** forward claim that those
libraries would enter in the change-3 hooks. The escalated BF-3 (no War-Log cold-seed query) is homed to
the Phase-5 backend predecessor sweep.

**Phase 4 change 3c (the dependency-graph DAG)** — the
[`add-frontend-dependency-graph`](../../openspec/changes/archive/) change landed one new capability
([`frontend-dependency-graph`](../../openspec/specs/frontend-dependency-graph/spec.md)): the §17.2 symmetric
DAG as three artifacts on the deployed four layers — a hand-rolled deterministic pure layout module
(`hooks/dag/layout.ts`: longest-path depth ranking + a cycle guard, centerline-mirror within-layer ordering,
cubic-bezier edges, a `horizontal|vertical` axis-swap), the `useDependencyGraph` hook (joining
`Dependencies` + `Beads` with the two-topic **join-skew contract** — placeholder nodes + held edges, never a
dropped edge / undefined status / NaN), and a props-only SVG `<DependencyGraph>` (status on the border only,
neutral-seam edges, real-DOM legend, focusable nodes). It **accepts the new ADR-020** (hand-roll vs buy: a
graph-layout library would be overridden at its crossing-minimization core — the impedance-mismatch
anti-pattern — so a ~250-line dependency-free pure module is the right call; placement is hooks-owned
*presentation-derivation*, not `domain/`), proven by golden-layout snapshots + eight Storybook
visual-regression baselines + axe, with **zero new runtime dependencies**. No backend touched. The 90°
rotation ships as a layout parameter; the breakpoint→orientation wiring (change-4), the node→router jump,
the bento⇄graph toggle + bead-bento grid, and the dependency-aware bead picker (all Phase-5) are homed in
the durable phase-4 plan ledger.
