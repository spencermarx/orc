## ADDED Requirements

### Requirement: The v3 migration — typed project class, repo location, bead detail + identity
A **contiguous versioned-step migration (v2 → v3)** SHALL add (the prior step 2 is **not** edited;
`SCHEMA_VERSION`→3; the v2-hardcoded tests advance): on **`project`** — `repo_path`/`worktree_root`
(nullable), `default_branch TEXT NOT NULL DEFAULT 'main'`, and a **`kind` discriminant**
(`CHECK (kind IN ('system','real'))`, backfilling `proj-system` to `system`) with a table-level
**`CHECK (kind='system' OR (repo_path IS NOT NULL AND worktree_root IS NOT NULL))`** — so "a real project
has a repo" is **schema-enforced** and the system-project exemption (never orchestrated, never
git-executed) keys off a typed discriminant, not magic-id comparisons; on **`bead`** — `description`,
`acceptance_criteria`, and the provision-recorded **`branch`**/**`worktree`** (nullable until provisioned);
on **`goal`** — the involve-override carriers. The command seam SHALL build the `*Created` events,
write-model rows, and projections with the new fields.

#### Scenario: The v3 migration lands typed and constraint-checked
- **WHEN** the daemon boots against an on-disk v2 schema
- **THEN** the v3 step adds the columns + the `kind` discriminant + the CHECK (the `proj-system` row backfilled
  to `kind='system'`), advances `schema_migrations` to 3 under the deployed boot order, idempotently
- **AND** inserting a `real` project without a repo location violates the CHECK (illegal state
  unrepresentable at the schema), and the `SCHEMA_VERSION`-dependent tests assert v3
