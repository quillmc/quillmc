//! Entity AI, Pathfinder Goal, and navigation engine (MythicMobs/Citizens style).

use std::sync::{Arc, Mutex};

/// A single AI task or behavioral goal executed by an entity.
pub trait PathfinderGoal: Send + Sync {
    /// Whether this goal should be started.
    fn can_use(&self, entity_id: i32) -> bool;

    /// Whether an already active goal should continue running.
    fn can_continue_to_use(&self, entity_id: i32) -> bool {
        self.can_use(entity_id)
    }

    /// Invoked once when the goal transitions from inactive to active.
    fn start(&mut self, _entity_id: i32) {}

    /// Invoked every server tick while this goal is active.
    fn tick(&mut self, _entity_id: i32) {}

    /// Invoked once when the goal ceases execution.
    fn stop(&mut self, _entity_id: i32) {}
}

/// A prioritized goal wrapper.
struct PrioritizedGoal {
    priority: u32,
    running: bool,
    goal: Box<dyn PathfinderGoal>,
}

/// Manages and ticks prioritized AI goals for an entity.
#[derive(Default)]
pub struct GoalSelector {
    goals: Vec<PrioritizedGoal>,
}

impl GoalSelector {
    pub fn new() -> Self {
        Self { goals: Vec::new() }
    }

    /// Add a goal with priority (lower number = higher priority).
    pub fn add_goal(&mut self, priority: u32, goal: Box<dyn PathfinderGoal>) {
        self.goals.push(PrioritizedGoal {
            priority,
            running: false,
            goal,
        });
        self.goals.sort_by_key(|g| g.priority);
    }

    /// Ticks the goal selector for a given entity id.
    pub fn tick(&mut self, entity_id: i32) {
        for p_goal in &mut self.goals {
            if p_goal.running {
                if !p_goal.goal.can_continue_to_use(entity_id) {
                    p_goal.running = false;
                    p_goal.goal.stop(entity_id);
                } else {
                    p_goal.goal.tick(entity_id);
                }
            } else if p_goal.goal.can_use(entity_id) {
                p_goal.running = true;
                p_goal.goal.start(entity_id);
                p_goal.goal.tick(entity_id);
            }
        }
    }
}

// Built-in Goals

/// AI Goal: Entity looks at any player within a given radius.
pub struct LookAtPlayerGoal {
    pub radius: f64,
    pub target_detected: bool,
}

impl LookAtPlayerGoal {
    pub fn new(radius: f64) -> Self {
        Self {
            radius,
            target_detected: false,
        }
    }
}

impl PathfinderGoal for LookAtPlayerGoal {
    fn can_use(&self, _entity_id: i32) -> bool {
        // Can be evaluated against player positions
        true
    }

    fn tick(&mut self, _entity_id: i32) {
        self.target_detected = true;
    }

    fn stop(&mut self, _entity_id: i32) {
        self.target_detected = false;
    }
}

/// AI Goal: Entity attacks target when within reach.
pub struct MeleeAttackGoal {
    pub attack_range: f64,
    pub cooldown_ticks: u32,
    pub current_cooldown: u32,
    pub attack_count: Arc<Mutex<u32>>,
}

impl MeleeAttackGoal {
    pub fn new(attack_range: f64, cooldown_ticks: u32) -> Self {
        Self {
            attack_range,
            cooldown_ticks,
            current_cooldown: 0,
            attack_count: Arc::new(Mutex::new(0)),
        }
    }
}

impl PathfinderGoal for MeleeAttackGoal {
    fn can_use(&self, _entity_id: i32) -> bool {
        true
    }

    fn tick(&mut self, _entity_id: i32) {
        if self.current_cooldown == 0 {
            *self.attack_count.lock().unwrap() += 1;
            self.current_cooldown = self.cooldown_ticks;
        } else {
            self.current_cooldown -= 1;
        }
    }
}

/// AI Goal: Entity wanders randomly around an anchor area.
pub struct RandomStrollGoal {
    pub speed_modifier: f64,
    pub interval_ticks: u32,
    pub timer: u32,
}

impl RandomStrollGoal {
    pub fn new(speed_modifier: f64, interval_ticks: u32) -> Self {
        Self {
            speed_modifier,
            interval_ticks,
            timer: 0,
        }
    }
}

impl PathfinderGoal for RandomStrollGoal {
    fn can_use(&self, _entity_id: i32) -> bool {
        true
    }

    fn tick(&mut self, _entity_id: i32) {
        self.timer += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_goal_selector_lifecycle() {
        let mut selector = GoalSelector::new();
        let attack = MeleeAttackGoal::new(2.5, 1);
        let attack_counter = attack.attack_count.clone();

        selector.add_goal(1, Box::new(attack));
        selector.add_goal(2, Box::new(LookAtPlayerGoal::new(8.0)));

        // Tick 1
        selector.tick(42);
        assert_eq!(*attack_counter.lock().unwrap(), 1);

        // Tick 2 (cooldown)
        selector.tick(42);
        assert_eq!(*attack_counter.lock().unwrap(), 1);

        // Tick 3 (cooldown finished, next attack)
        selector.tick(42);
        assert_eq!(*attack_counter.lock().unwrap(), 2);
    }
}
