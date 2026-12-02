//! Event system for the Quill plugin API.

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

