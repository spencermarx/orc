//! The **read-model fold** — Phase-2 activity events → the orchestration projection (projects/goals/
//! beads + open conditions + withheld gates), plus the data-driven on-entry phase action (ADR-005).

use orc_protocol::domain::{
    AgentRole, ConditionKind, DomainStatusKind, EntityRef, EventKind, GateKind, GoalId,
    LifecyclePhase, ProjectId,
};

use crate::fold::{EngineCommand, GitOp};
use crate::phase_action::{InvolveMoment, LaunchSpec, PhaseAction};

use super::delivery::{deliver, maybe_complete_goal};
use super::{
    compose_brief, config_for, goal_review_brief, involve_for_moment, launch, scout_brief,
    send_prompt, set_bead_status, withhold, BeadOrch, GoalOrch, OrchestrationState, ProjectOrch,
};

/// Fold one Phase-2 activity event into the orchestration read model, emitting the follow-on policy
/// commands a state change implies (wave dispatch on a completed bead; the on-entry phase action when a
/// goal advances). Exhaustive over [`EventKind`] (no catch-all).
pub fn activity(
    orch: &mut OrchestrationState,
    project: ProjectId,
    event: EventKind,
    _now_ms: u64,
) -> Vec<EngineCommand> {
    match event {
        EventKind::ProjectCreated {
            project: p,
            workspace,
            ..
        } => {
            // A newly-created project starts at the documented defaults; its real resolved config
            // (incl. posture) arrives via `configure` + the `ProjectConfigResolved` activity the
            // loader emits right after creation (and again at boot / on re-resolve). The workspace is
            // recorded so the 3c budget circuit-breaker can check a workspace-scoped cap.
            let entry = orch
                .projects
                .entry(p)
                .or_insert_with(|| ProjectOrch::new_in_workspace(workspace.clone()));
            entry.workspace = workspace;
            vec![]
        }
        EventKind::ProjectConfigResolved {
            project: p,
            posture,
        } => {
            // The read-model mirror of the loader's resolution (the full config arrives via
            // `configure`; the activity stream records the posture so replay stays honest).
            let entry = orch
                .projects
                .entry(p)
                .or_insert_with(|| ProjectOrch::new_with_config(Default::default()));
            entry.config.posture = posture;
            vec![]
        }
        EventKind::GoalCreated {
            goal,
            project: p,
            name,
            phase,
            involve,
            planning_seed,
            ..
        } => {
            orch.goals.insert(
                goal.clone(),
                GoalOrch {
                    project: p.clone(),
                    name,
                    planning_seed,
                    phase,
                    involve,
                    run: None,
                    goal_review_round: 0,
                    goal_review_verdict_passed: false,
                    delivered: false,
                    plan: None,
                    plan_version: 0,
                    board_members_live: 0,
                },
            );
            // Provision the goal branch off the project's default branch on the LIVE path (the
            // shell executes against the real repo; never for a system project — the shell keys
            // off the typed class discriminant), then provision the goal's **Captain** — the only
            // agent of the captain↔project tier (the fold itself is the deterministic project/root
            // orchestrator). The Captain inhabits the goal for its whole lifecycle on the one live
            // launch path (bound via `run_binding.role=Captain`, cap-counted, continuity-reconciled);
            // it synthesizes the board's plan during Plan and is the run `execute_delivery` drives.
            // Without it the board has no one to synthesize and `execute_delivery` finds `g.run=None`.
            // No kickoff at creation — the Captain idles until the board-launch seam prompts its
            // synthesis (the edge, which holds the run identity + the routed `bead_creation` hook).
            let config = config_for(orch, &p);
            let harness = config.harness;
            // Route the branch-naming hook to the naming seam (verbatim, unparsed — the engine never
            // parses a hook); `None` = built-in naming. The store records it as the goal branch's
            // description (G4 — no dead config: the resolved `branching` hook now reaches a consumer).
            let branching = config.branching.as_ref().map(|h| h.text().to_owned());
            let mut cmds = vec![EngineCommand::Git(GitOp::CreateGoalBranch {
                project: p.clone(),
                goal: goal.clone(),
                branching,
            })];
            // The rail starts in production: a real `CreateGoal` enters at the rail-start phase
            // (Investigate) and the fold drives it forward end to end with no pre-seeded downstream
            // `phase:`. At the rail start the fold provisions the goal's **Captain** (the only agent of
            // the captain↔project tier — the fold itself is the deterministic project/root
            // orchestrator) inhabiting the goal for its whole lifecycle on the one live launch path
            // (bound via `run_binding.role=Captain`, cap-uncounted but fleet-supervised,
            // continuity-reconciled), and fires the rail-start phase's on-entry action (launch the
            // Scout). Without the Captain the board has no one to synthesize and `execute_delivery`
            // finds `g.run=None`. (A goal created directly at a downstream phase — a test/seed shortcut
            // that does not exercise the captain tier — provisions neither; it drives its on-entry
            // action via the `GoalPhaseSet` it sets, exactly as today.)
            if phase == LifecyclePhase::Investigate {
                cmds.push(launch(
                    harness,
                    AgentRole::Captain,
                    EntityRef::Goal(goal.clone()),
                    format!("captain for goal {}", goal.as_str()),
                    None,
                ));
                cmds.extend(on_enter_phase(orch, goal, phase));
            }
            cmds
        }
        EventKind::BeadCreated {
            bead,
            goal,
            project: p,
            title,
            description,
            acceptance_criteria,
        } => {
            orch.beads.insert(
                bead,
                BeadOrch {
                    project: p,
                    goal,
                    title,
                    description,
                    acceptance_criteria,
                    status: DomainStatusKind::Pending,
                    assignee: None,
                    merged: false,
                    dispatched: false,
                    review_round: 0,
                    resolving_conflict: false,
                },
            );
            vec![]
        }
        EventKind::GoalPhaseSet { goal, phase } => {
            if let Some(g) = orch.goals.get_mut(&goal) {
                // Entering Review from a non-Review phase is a new goal-review round — the same rule
                // the store applies to the authoritative `goal_review` column (a projection that
                // agrees by construction). A fresh round resets the composed-gate verdict half.
                if matches!(phase, LifecyclePhase::Review) && g.phase != LifecyclePhase::Review {
                    g.goal_review_round += 1;
                    g.goal_review_verdict_passed = false;
                }
                g.phase = phase;
            }
            on_enter_phase(orch, goal, phase)
        }
        EventKind::BeadDependencyAdded { .. } => vec![],
        EventKind::BeadAssigned { bead, run } => {
            // Mutate the bead first, capturing what the brief needs; the mutable borrow must end before
            // `config_for` (an immutable borrow of `orch`).
            let info = {
                let Some(b) = orch.beads.get_mut(&bead) else {
                    return vec![];
                };
                b.assignee = run.clone();
                match run {
                    Some(r) => {
                        // Dispatch confirmed: move to Building and deliver the composed brief (worktree
                        // setup hook routed as the engineer's first action).
                        b.dispatched = true;
                        b.status = DomainStatusKind::Building;
                        Some((r, b.clone()))
                    }
                    None => {
                        b.dispatched = false;
                        None
                    }
                }
            };
            match info {
                Some((r, b)) => {
                    let goal_name = orch
                        .goals
                        .get(&b.goal)
                        .map(|g| g.name.clone())
                        .unwrap_or_else(|| b.goal.as_str().to_owned());
                    let config = config_for(orch, &b.project);
                    let brief = compose_brief(&b, &goal_name, &config);
                    vec![
                        send_prompt(&r, brief),
                        set_bead_status(&b.project, &bead, DomainStatusKind::Building),
                    ]
                }
                None => vec![],
            }
        }
        EventKind::BeadStatusSet { bead, status } => {
            // The event now carries the **round-bearing** `DomainStatus`; the in-memory projection
            // tracks the discriminant (`b.status`) + the round (`b.review_round`) separately.
            let kind = status.kind();
            if let Some(b) = orch.beads.get_mut(&bead) {
                // Entering Reviewing from a non-Reviewing status is a new review round — the same
                // increment rule the store applies to the authoritative `bead_review` column (and the
                // seam stamps onto the event's round), folded over the same ordered stream: this
                // projection and the store column agree by construction. The event's round value rides
                // the WIRE (`BeadView`/`BeadStatusSet`); the fold re-derives its own counter.
                if matches!(kind, DomainStatusKind::Reviewing)
                    && b.status != DomainStatusKind::Reviewing
                {
                    b.review_round += 1;
                }
                b.status = kind;
            }
            if matches!(kind, DomainStatusKind::Done) {
                // A completed bead unblocks dependents (wave) and may complete its goal (review gate).
                let mut cmds = vec![EngineCommand::EvaluateReady {
                    project: project.clone(),
                }];
                cmds.extend(maybe_complete_goal(orch, &bead));
                cmds
            } else {
                vec![]
            }
        }
        EventKind::ConditionEmitted {
            kind, on, cause, ..
        } => {
            // 3c — a budget Escalation opens the scope's circuit-breaker (the cross-cutting projection).
            orch.note_condition_emitted(kind, &on, cause);
            if let Some(p) = orch.projects.get_mut(&project) {
                if !p.open.iter().any(|(k, e)| *k == kind && *e == on) {
                    p.open.push((kind, on));
                }
            }
            vec![]
        }
        EventKind::ConditionResolved { trigger, on } => {
            // 3c — an EscalationHandled clears any budget pause on the scope (the autonomous un-pause).
            orch.note_condition_resolved(trigger, &on);
            if let Some(p) = orch.projects.get_mut(&project) {
                // Resolve every open kind whose descriptor's auto-resolve trigger matches the key.
                p.open
                    .retain(|(k, e)| !(*e == on && k.descriptor().auto_resolve_on == trigger));
            }
            vec![]
        }
        EventKind::GateWithheld { kind, on } => {
            // Mirror the durable `withheld_gate` table into the read-model projection (at most one
            // per entity — the store PK enforces it; here we replace any prior key on the entity).
            if let Some(p) = orch.projects.get_mut(&project) {
                p.withheld.retain(|(_, e)| *e != on);
                p.withheld.push((kind, on));
            }
            vec![]
        }
        EventKind::GateReleased { on, .. } => {
            if let Some(p) = orch.projects.get_mut(&project) {
                p.withheld.retain(|(_, e)| *e != on);
            }
            vec![]
        }
        // Agent-liveness/spawn/output events carry no orchestration read-model mutation (health is the
        // fleet fold's; the run→entity binding + the mechanical QUESTION mapping are the shell's).
        EventKind::DaemonReady { .. }
        | EventKind::AgentSpawned { .. }
        | EventKind::AgentOutput { .. }
        | EventKind::AgentRunStateChanged { .. }
        | EventKind::AgentAwaitingInput { .. }
        | EventKind::AgentRespawned { .. }
        | EventKind::AgentReaped { .. }
        // The UI read-projection live deltas (CostUpdated / PlanRevised / ReviewVerdictReached) are
        // **edge-emitted** wire deltas, not folded inputs — they carry no orchestration read-model
        // mutation (cost is its own bounded context; the plan/verdict consequences fold via their own
        // events). They are no-ops here.
        | EventKind::CostUpdated { .. }
        | EventKind::PlanRevised { .. }
        | EventKind::ReviewVerdictReached { .. } => vec![],
    }
}

/// The data-driven on-entry action for a phase (ADR-005: read the descriptor, never branch on the
/// variant). Investigate/Review launch their ephemeral role; Dispatch asks the shell to evaluate
/// `ready`; the Plan gate pauses + raises `PLAN_REVIEW`; the Review entry raises `GOAL_REVIEW`; the
/// Deliver entry runs the delivery handler. All keyed by the descriptor's fields, not the variant.
pub(crate) fn on_enter_phase(
    orch: &mut OrchestrationState,
    goal: GoalId,
    phase: LifecyclePhase,
) -> Vec<EngineCommand> {
    let Some(g) = orch.goals.get(&goal) else {
        return vec![];
    };
    let project = g.project.clone();
    let involve = g.involve.clone();
    let action = PhaseAction::for_phase(phase);
    let config = config_for(orch, &project);
    let on = EntityRef::Goal(goal.clone());
    let mut cmds = vec![];
    // The on-entry launch is **data** (ADR-005 / 3b's `LaunchSpec`): a single ephemeral role inhabits
    // the goal, the whole co-planning board roster launches (expanded at the edge), or nothing — no
    // `if phase == Plan` branch.
    match action.launch_on_entry {
        LaunchSpec::None => {}
        LaunchSpec::Role(role) => {
            // The Review-entry goal reviewer receives the routed goal-review instructions + judgment
            // hook as its kickoff (never `None` — a real reviewer would park at its prompt); other
            // on-entry ephemerals (the Investigate Scout) carry no kickoff.
            let kickoff = match role {
                AgentRole::Reviewer => Some(goal_review_brief(&config)),
                // The Investigate Scout receives the built-in investigation brief (without a kickoff a
                // real scout would park); its findings seed the board's planning context (G5).
                AgentRole::Scout => Some(scout_brief()),
                _ => None,
            };
            cmds.push(launch(
                config.harness,
                role,
                on.clone(),
                format!("{} for goal {}", role.label(), goal.as_str()),
                kickoff,
            ));
        }
        // The board roster: the fold names the intent; the edge resolves `ResolvedConfig.roster` (with
        // the 3b default-five fallback) and launches each member, feeding back `BoardLaunched`.
        LaunchSpec::Roster => cmds.push(EngineCommand::LaunchRoster { goal: goal.clone() }),
    }
    if action.dispatches_on_entry {
        cmds.push(EngineCommand::EvaluateReady {
            project: project.clone(),
        });
    }
    match action.condition {
        // Delivery is a rich handler (configured pipeline vs manual presentation + GOAL_COMPLETE).
        Some(ConditionKind::Delivery) => cmds.extend(deliver(orch, &goal)),
        // A per-goal involve-me gate, resolved via the one exhaustive `involve_for_moment` accessor
        // (a per-goal override beats the project default). Exhaustive over the moment — no catch-all.
        Some(_) => {
            if let Some(moment) = action.involve {
                match moment {
                    // GOAL_REVIEW is a DURABLE blocking gate (condition + withheld gate), composed
                    // with the reviewer verdict — withheld on entry when the human is involved.
                    InvolveMoment::GoalReview => {
                        if involve_for_moment(moment, &involve, &config).pauses() {
                            cmds.extend(withhold(orch, &project, GateKind::GoalReview, &on));
                        }
                    }
                    // 3b — the Plan involve gate is consulted at the **present** (post Captain
                    // synthesis), not on bare Plan entry: the durable `GateKind::Plan` withhold lands
                    // in `board::plan_synthesized`. The deployed condition-only PLAN_REVIEW-on-entry
                    // emit is **deleted** (direct cutover) — there is no second emit mechanism.
                    InvolveMoment::Plan => {}
                    // Delivery's condition is handled by the `deliver()` arm above; never reached here.
                    InvolveMoment::Delivery => {}
                }
            }
        }
        None => {}
    }
    cmds
}
