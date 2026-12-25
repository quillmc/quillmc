//! Event system for the Quill plugin API.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum EventPriority {
    Lowest = 0,
    Low = 1,
    #[default]
    Normal = 2,
    High = 3,
    Highest = 4,
    Monitor = 5,
}

impl EventPriority {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "lowest" | "0" => Some(Self::Lowest),
            "low" | "1" => Some(Self::Low),
            "normal" | "2" => Some(Self::Normal),
            "high" | "3" => Some(Self::High),
            "highest" | "4" => Some(Self::Highest),
            "monitor" | "5" => Some(Self::Monitor),
            _ => None,
        }
    }

    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Lowest),
            1 => Some(Self::Low),
            2 => Some(Self::Normal),
            3 => Some(Self::High),
            4 => Some(Self::Highest),
            5 => Some(Self::Monitor),
            _ => None,
        }
    }

    pub fn is_monitor(self) -> bool {
        matches!(self, Self::Monitor)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SharedValue {
    Str(String),
    Int(i64),
    Float(f64),
    Bool(bool),
}

#[derive(Debug, Clone, Default)]
pub struct EventContext {
    values: BTreeMap<String, SharedValue>,
}

impl EventContext {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_str(&self, key: &str) -> Option<&str> {
        match self.values.get(key) {
            Some(SharedValue::Str(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn set_str(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.values
            .insert(key.into(), SharedValue::Str(value.into()));
    }

    pub fn get_i64(&self, key: &str) -> Option<i64> {
        match self.values.get(key) {
            Some(SharedValue::Int(v)) => Some(*v),
            _ => None,
        }
    }

    pub fn set_i64(&mut self, key: impl Into<String>, value: i64) {
        self.values.insert(key.into(), SharedValue::Int(value));
    }

    pub fn get_f64(&self, key: &str) -> Option<f64> {
        match self.values.get(key) {
            Some(SharedValue::Float(v)) => Some(*v),
            _ => None,
        }
    }

    pub fn set_f64(&mut self, key: impl Into<String>, value: f64) {
        self.values.insert(key.into(), SharedValue::Float(value));
    }

    pub fn get_bool(&self, key: &str) -> Option<bool> {
        match self.values.get(key) {
            Some(SharedValue::Bool(v)) => Some(*v),
            _ => None,
        }
    }

    pub fn set_bool(&mut self, key: impl Into<String>, value: bool) {
        self.values.insert(key.into(), SharedValue::Bool(value));
    }

    pub fn remove(&mut self, key: &str) -> Option<SharedValue> {
        self.values.remove(key)
    }

    pub fn clear(&mut self) {
        self.values.clear();
    }

    pub fn from_json(value: &serde_json::Value) -> Self {
        let mut context = Self::default();
        if let Some(object) = value.as_object() {
            for (key, value) in object {
                match value {
                    serde_json::Value::String(text) => context.set_str(key, text.clone()),
                    serde_json::Value::Bool(flag) => context.set_bool(key, *flag),
                    serde_json::Value::Number(number) => {
                        if let Some(int) = number.as_i64() {
                            context.set_i64(key, int);
                        } else if let Some(float) = number.as_f64() {
                            context.set_f64(key, float);
                        }
                    }
                    _ => {}
                }
            }
        }
        context
    }

    pub fn to_json(&self) -> serde_json::Value {
        let mut object = serde_json::Map::new();
        for (key, value) in &self.values {
            let json = match value {
                SharedValue::Str(text) => serde_json::Value::String(text.clone()),
                SharedValue::Int(int) => serde_json::Value::from(*int),
                SharedValue::Float(float) => serde_json::Value::from(*float),
                SharedValue::Bool(flag) => serde_json::Value::Bool(*flag),
            };
            object.insert(key.clone(), json);
        }
        serde_json::Value::Object(object)
    }
}

pub trait Event: 'static {
    fn name(&self) -> &'static str;
}

pub trait Cancellable {
    fn is_cancelled(&self) -> bool;
    fn set_cancelled(&mut self, cancelled: bool);
}

pub mod block;
pub mod entity;
pub mod inventory;
pub mod player;
pub mod server;
pub mod vehicle;
pub mod weather;
pub mod world;

pub use block::*;
pub use entity::*;
pub use inventory::*;
pub use player::*;
pub use server::*;
pub use vehicle::*;
pub use weather::*;
pub use world::*;

#[cfg(test)]
mod tests {
    use super::EventContext;

    #[test]
    fn event_context_round_trips_scalars() {
        let json = serde_json::json!({
            "name": "shop",
            "price": 10,
            "ratio": 0.5,
            "cancelled": false,
            "nested": { "ignored": true }
        });
        let context = EventContext::from_json(&json);
        assert_eq!(context.get_str("name"), Some("shop"));
        assert_eq!(context.get_i64("price"), Some(10));
        assert_eq!(context.get_f64("ratio"), Some(0.5));
        assert_eq!(context.get_bool("cancelled"), Some(false));
        assert_eq!(context.get_str("nested"), None);

        let mut context = EventContext::new();
        context.set_str("result", "ok");
        context.set_bool("cancelled", true);
        let out = context.to_json();
        assert_eq!(out["result"], "ok");
        assert_eq!(out["cancelled"], true);
    }
}
