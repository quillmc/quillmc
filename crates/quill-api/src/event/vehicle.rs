//! Vehicle-related events mirroring Paper/Bukkit's `org.bukkit.event.vehicle.*`.

use crate::event::{Cancellable, Event};
use crate::types::Location;

#[derive(Debug, Clone)]
pub struct VehicleEnterEvent {
    pub vehicle_entity_id: i32,
    pub entered_entity_id: i32,
    pub cancelled: bool,
}

impl Event for VehicleEnterEvent {
    fn name(&self) -> &'static str {
        "VehicleEnterEvent"
    }
}

impl Cancellable for VehicleEnterEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct VehicleExitEvent {
    pub vehicle_entity_id: i32,
    pub exited_entity_id: i32,
    pub cancelled: bool,
}

impl Event for VehicleExitEvent {
    fn name(&self) -> &'static str {
        "VehicleExitEvent"
    }
}

impl Cancellable for VehicleExitEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct VehicleMoveEvent {
    pub vehicle_entity_id: i32,
    pub from: Location,
    pub to: Location,
}

impl Event for VehicleMoveEvent {
    fn name(&self) -> &'static str {
        "VehicleMoveEvent"
    }
}

#[derive(Debug, Clone)]
pub struct VehicleDamageEvent {
    pub vehicle_entity_id: i32,
    pub attacker_entity_id: Option<i32>,
    pub damage: f32,
    pub cancelled: bool,
}

impl Event for VehicleDamageEvent {
    fn name(&self) -> &'static str {
        "VehicleDamageEvent"
    }
}

impl Cancellable for VehicleDamageEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct VehicleDestroyEvent {
    pub vehicle_entity_id: i32,
    pub attacker_entity_id: Option<i32>,
    pub cancelled: bool,
}

impl Event for VehicleDestroyEvent {
    fn name(&self) -> &'static str {
        "VehicleDestroyEvent"
    }
}

impl Cancellable for VehicleDestroyEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}
