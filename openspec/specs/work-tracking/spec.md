# work-tracking Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-2-state-engine. Update Purpose after archive.
## Requirements
### Requirement: Work-items in SQLite behind a trait
Work-items (beads) SHALL be persisted in **SQLite** behind a `WorkTracking` trait (the shipped default),
each carrying a **status** and a nullable **assignee/run** column. There SHALL be no separate Dolt/Beads
store and no cross-store mirror.

#### Scenario: Beads persist in the SQLite store with status and assignee
- **WHEN** a bead is created
- **THEN** it is stored in SQLite via the `WorkTracking` trait with its status and a null assignee, with no
  external work-tracking store involved

### Requirement: Acyclic dependency graph enforced at write time
Bead dependencies SHALL be stored as edges that form a **DAG**; a dependency edge that would introduce a
**cycle** SHALL be **rejected** at write time.

#### Scenario: A cycle-introducing dependency is rejected
- **WHEN** adding a dependency `A → B` while a path `B → … → A` already exists
- **THEN** the write is rejected and the dependency graph stays acyclic

### Requirement: The ready query
A **`ready`** query SHALL return the beads that are **unassigned** (`assignee IS NULL`) and whose
dependencies are all **done** — where "done" means the bead's status is `Done` **and** its merge into the
goal branch has been recorded (per `git-topology` cross-system consistency).

#### Scenario: ready returns only unblocked, unassigned beads
- **WHEN** bead B depends on bead A, A is done (status `Done` and merge recorded), and B is unassigned
- **THEN** `ready` includes B
- **AND** while A is not done, or B has an assignee, `ready` excludes B

