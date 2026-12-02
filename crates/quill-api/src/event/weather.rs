//! Weather-related events mirroring Paper/Bukkit's `org.bukkit.event.weather.*`.

use crate::event::{Cancellable, Event};
use crate::types::BlockPos;

#[derive(Debug, Clone)]
pub struct WeatherChangeEvent {
    pub world_name: String,
    pub to_weather_state: bool,
    pub cancelled: bool,
}

impl Event for WeatherChangeEvent {
    fn name(&self) -> &'static str {
        "WeatherChangeEvent"
    }
}

impl Cancellable for WeatherChangeEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct ThunderChangeEvent {
    pub world_name: String,
    pub to_thunder_state: bool,
    pub cancelled: bool,
}

impl Event for ThunderChangeEvent {
    fn name(&self) -> &'static str {
        "ThunderChangeEvent"
    }
}

impl Cancellable for ThunderChangeEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct LightningStrikeEvent {
    pub world_name: String,
    pub pos: BlockPos,
    pub cancelled: bool,
}

impl Event for LightningStrikeEvent {
    fn name(&self) -> &'static str {
        "LightningStrikeEvent"
    }
}

impl Cancellable for LightningStrikeEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}
