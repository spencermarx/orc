# ADR-027: Resilience e2e assert fold-derived signals, not deferred-capability transcript content; cold-open Session scrollback is a homed feature (BF-11), not a swallowed gap

- **Status:** **Accepted**
- **Source of truth:** `e2e/tests/r10-shell-resilience.spec.ts` (the assertion discipline) and [`backend-follow-ups.md`](../../v2-specs/_planning/backend-follow-ups.md) **BF-11** (the homed cold-open Session scrollback). This ADR records the `add-project-surface` round-2 architecture board (lead architect · lead test engineer · Vladimir Khorikov · Martin Fowler, 2026-06-21) convened to root-cause a flaky R10 assertion.
- **Supplements / extends:** [`wire-protocol`](../../openspec/specs/wire-protocol/spec.md) (AgentStream ephemerality) and `frontend-stream-parser` (the alt-screen repaint model); BF-D1 (the declined mid-stream lag signal); [ADR-023](ADR-023-degraded-shell-render-map-live-dock.md) (the R9 connection/degraded render map).

## Context
R10 (the change-4b resilience e2e) asserted `toContainText("fake-agent ready")` — the agent's **first** output
line, printed at spawn **before** the client can subscribe to the run's `AgentStream` (the subscription needs
the `AgentSpawned` Fleet delta first). A cold `AgentStream` subscribe is ephemeral/non-replayed, so a late
subscriber is **not guaranteed** to receive pre-subscription output: on a fast machine the subscribe won the
race; under load it lost. Fixing only that assertion exposed two more transcript-content assertions racing the
**same** deferred capability — the cassette's full-screen working-frame repaints (the homed BF-4 alt-screen
repaint model) overwrite a plain output line (`edit applied`) within ~one tick, so it is visible for ~80 ms.

The board resolved a 2-2 split on a **factual** question: is cold-open scrollback *declined* or *required*?
**Declined?** No — BF-D1 declined a **mid-stream lag-recovery signal** (the `Resync`/reconnect path → honest
seam), a different event. **Required?** Yes — the Design Spec (§17.1 / "3–6 lines of **actual scrollback**")
requires it, and it is already homed as the Phase-5 Session scrollback. But it is an **unbuilt** feature with
named design dependencies (bounded recent-frame / `capture-pane` snapshot, alt-screen-safe boundary, the
parser-corpus hardening) — too consequential to rush into a `subscribe()` patch merely to unblock a test (that
would be the test driving the implementation — explicitly forbidden by the product owner).

## Decision
**Two rulings, applied together (Khorikov's classicist discipline: assert real observable behavior via real
collaborators, deterministically; never let the test damage the design).**

1. **Resilience e2e assert GUARANTEED, fold-derived signals — never transcript *content* that depends on a
   deferred capability.** R10 now asserts the sustained live spinner (`thinking…`, parsed, escapes consumed,
   cursor), the Composer/Approve-Deny affordances, the honest `reconnected` seam (a fold/ring flag + static
   label, which itself proves the post-answer live stream resumed), the reconnect banner + connection status,
   and that the run **survived** the resume (`session-waiting` absent). These are deterministic regardless of
   subscribe timing or the parser's alt-screen fidelity. Proven: R10 now runs in a constant **9.9 s** (the
   raced version burned 15 s on timeouts and failed intermittently) across repeated runs.
2. **Cold-open Session scrollback is built RIGHT, as its own change (BF-11), with its OWN behavioral test** —
   "opening a Session for a running agent shows its recent output." The fold **surfaces** any protocol error
   rather than swallowing it (ADR-026); the reconnect seam (`from > 0`) stays exactly as-is; only the cold
   subscribe (`from == 0`) will replay a **bounded** recent frame.

## Consequences
- The R10 flake is eradicated at its source (the test no longer depends on un-guaranteed transient state), not
  papered over — and the real product gap it surfaced is scheduled, not hidden.
- **Precedent:** every resilience/surface e2e asserts its system's *guaranteed* observable behavior; a behavior
  that depends on an unbuilt/deferred capability is tested **with that capability's change**, never smuggled
  into an unrelated lane. The test must not drive the implementation.
- BF-11 carries the cold-open scrollback design (bounded, alt-screen-safe) + its behavioral test; BF-D1's
  reconnect-seam decision is untouched.
