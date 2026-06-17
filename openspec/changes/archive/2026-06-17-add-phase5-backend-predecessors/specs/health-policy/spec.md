## MODIFIED Requirements

### Requirement: Engine HealthPolicy folds facts and timeouts

The engine SHALL fold `LivenessFact`s plus per-project timeouts and an injected clock into domain health
transitions, as part of the pure fold with **zero I/O**. The progression SHALL be: Working/Idle/Awaiting →
**Stalled** (stall timeout elapsed without progress) → **respawn** (restart timeout) → **Dead** (bounded
respawns exhausted). Timeouts SHALL be exercised under virtualized time. The boot path SHALL **resolve the
`HealthPolicy` from configuration** rather than always using the hard-coded `Default`: the daemon SHALL read
**`ORC_HEALTH_STALL_MS` / `ORC_HEALTH_RESTART_MS` / `ORC_HEALTH_MAX_RESPAWNS`** env overrides in
`DaemonConfig::from_env` (parsed exactly as the deployed `ORC_PORT`/`ORC_TOKEN` are) and thread the resolved
policy through `ServeConfig` → `serve()` into the engine's initial `FleetState` (a policy-bearing
constructor, replacing the no-policy boot). **Production defaults SHALL be unchanged** (`HealthPolicy::default()`
= 15 min stall / 30 min restart / 3 respawns) — only an explicitly-set env var overrides them, so an e2e
daemon can run a fast policy and drive stall→respawn end-to-end in wall-clock time.

#### Scenario: Stall then restart then dead, under virtual time

- **WHEN** an agent produces no progress and virtual time advances past the stall, then restart, then
  bounded-respawn limits
- **THEN** the engine transitions it Stalled → respawn → Dead, emitting the corresponding effects, with no
  real-clock waiting

#### Scenario: A boot env override drives a fast policy; defaults are otherwise unchanged

- **WHEN** the daemon boots with `ORC_HEALTH_STALL_MS`/`ORC_HEALTH_RESTART_MS`/`ORC_HEALTH_MAX_RESPAWNS` set
- **THEN** the engine's `FleetState` is constructed with that resolved `HealthPolicy` (the live fleet
  stalls/respawns on those timers), and with the env vars unset the policy is the unchanged production
  default (15 min / 30 min / 3)
