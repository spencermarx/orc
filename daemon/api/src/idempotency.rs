//! Command idempotency (§4.5).
//!
//! Every command carries an [`IdempotencyKey`]. The registry applies a key's effect exactly once;
//! a re-delivery returns the original result and runs no side effect a second time.

use std::collections::HashMap;

use orc_protocol::domain::IdempotencyKey;
use orc_protocol::wire::CommandOutcome;

/// Remembers which idempotency keys have been applied and their recorded outcome.
#[derive(Debug, Default)]
pub struct IdempotencyRegistry {
    applied: HashMap<IdempotencyKey, CommandOutcome>,
}

/// Whether an `apply` actually ran the effect or replayed a prior result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Applied {
    /// The effect ran for the first time, producing this outcome.
    First(CommandOutcome),
    /// A duplicate; the original outcome is replayed and no effect ran.
    Duplicate(CommandOutcome),
}

impl Applied {
    pub fn outcome(&self) -> &CommandOutcome {
        match self {
            Applied::First(o) | Applied::Duplicate(o) => o,
        }
    }

    pub fn is_duplicate(&self) -> bool {
        matches!(self, Applied::Duplicate(_))
    }
}

impl IdempotencyRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Apply `effect` for `key` exactly once. On a known key, replay the recorded outcome without
    /// running `effect` again.
    pub fn apply_once<F>(&mut self, key: &IdempotencyKey, effect: F) -> Applied
    where
        F: FnOnce() -> CommandOutcome,
    {
        if let Some(prev) = self.applied.get(key) {
            return Applied::Duplicate(prev.clone());
        }
        let outcome = effect();
        self.applied.insert(key.clone(), outcome.clone());
        Applied::First(outcome)
    }

    /// The recorded outcome for a key, if it has already been applied. For commands whose effect has
    /// side effects that cannot run inside [`Self::apply_once`]'s closure, pair this with
    /// [`Self::record`].
    pub fn seen(&self, key: &IdempotencyKey) -> Option<CommandOutcome> {
        self.applied.get(key).cloned()
    }

    /// Record a key's outcome after running its effect.
    pub fn record(&mut self, key: &IdempotencyKey, outcome: CommandOutcome) {
        self.applied.insert(key.clone(), outcome);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_command_applies_the_effect_once() {
        let mut reg = IdempotencyRegistry::new();
        let key = IdempotencyKey::new("k1");
        let mut side_effects = 0;

        let first = reg.apply_once(&key, || {
            side_effects += 1;
            CommandOutcome::Applied
        });
        let second = reg.apply_once(&key, || {
            side_effects += 1;
            CommandOutcome::Applied
        });

        assert_eq!(side_effects, 1, "the effect must run exactly once");
        assert!(!first.is_duplicate());
        assert!(second.is_duplicate());
        // The duplicate replays the original recorded result.
        assert_eq!(second.outcome(), &CommandOutcome::Applied);
    }

    #[test]
    fn distinct_keys_each_apply() {
        let mut reg = IdempotencyRegistry::new();
        let a = reg.apply_once(&IdempotencyKey::new("a"), || CommandOutcome::Applied);
        let b = reg.apply_once(&IdempotencyKey::new("b"), || CommandOutcome::Applied);
        assert!(!a.is_duplicate());
        assert!(!b.is_duplicate());
    }
}
