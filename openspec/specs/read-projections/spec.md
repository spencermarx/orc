# read-projections Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-2-state-engine. Update Purpose after archive.
## Requirements
### Requirement: Projections are deterministic folds over a totally-ordered log
Each read model SHALL be a **deterministic fold** over the activity log in its **single total order** (the
per-project monotonic `log_seq`, across all topics), materialized by the store. The fold logic SHALL be
pure (the engine stays zero-I/O; the store applies it). A projection spanning topics (e.g. the Inbox)
SHALL fold that same total order, so its result is well-defined regardless of arrival interleaving.

#### Scenario: A cross-topic read model is the deterministic fold of the total order
- **WHEN** the activity log holds events across multiple topics
- **THEN** the read model is the deterministic fold of those events in the single total order, independent
  of the order they arrived in

### Requirement: Rebuild equals incremental fold
A full rebuild of any projection from the activity log — **replayed in the total order** — SHALL **equal**
the state produced by folding the same events incrementally in that order.

#### Scenario: Rebuild matches incremental
- **WHEN** a projection is built incrementally as events arrive and also rebuilt from scratch over the same
  log in its total order
- **THEN** the two resulting states are identical

### Requirement: Projection versioning
Each projection SHALL carry a **version**; bumping the version SHALL trigger a rebuild on the next boot.

#### Scenario: A version bump rebuilds
- **WHEN** a projection's version is increased
- **THEN** the daemon rebuilds that projection from the activity log on boot

