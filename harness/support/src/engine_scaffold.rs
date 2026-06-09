//! The engine **pure-fold test scaffold** (§5.4).
//!
//! A table-driven runner that folds a sequence of events through a pure `(state, event) →
//! (state', commands)` function with **zero I/O** — no tmux, no SQLite, no socket. Generic over the
//! state/event/command types so it serves any fold (Phase 0 ships the fleet fold; Phases 2–3 grow
//! the engine into it).

/// Fold every event through `fold`, returning the final state and the concatenation of all emitted
/// commands. Pure: it touches nothing but the supplied values.
pub fn apply_all<S, E, C>(
    fold: impl Fn(&S, E) -> (S, Vec<C>),
    initial: S,
    events: impl IntoIterator<Item = E>,
) -> (S, Vec<C>) {
    let mut state = initial;
    let mut commands = Vec::new();
    for event in events {
        let (next, mut emitted) = fold(&state, event);
        state = next;
        commands.append(&mut emitted);
    }
    (state, commands)
}

#[cfg(test)]
mod tests {
    use super::*;

    // A trivial pure fold (a counter) proving the scaffold drives any fold with zero I/O.
    fn counter_fold(state: &i32, event: i32) -> (i32, Vec<String>) {
        let next = state + event;
        let cmds = if next % 5 == 0 {
            vec![format!("milestone:{next}")]
        } else {
            vec![]
        };
        (next, cmds)
    }

    #[test]
    fn table_driven_fold_over_a_counter() {
        let cases = [
            (vec![1, 1, 1], 3, 0usize),
            (vec![2, 3], 5, 1usize),  // hits 5 → one milestone
            (vec![5, 5], 10, 2usize), // hits 5 then 10 → two milestones
        ];
        for (events, expect_state, expect_cmds) in cases {
            let (state, cmds) = apply_all(counter_fold, 0, events.clone());
            assert_eq!(state, expect_state, "events {events:?}");
            assert_eq!(cmds.len(), expect_cmds, "events {events:?}");
        }
    }
}
