//! Quill Plugin API for Horizon-based Minecraft servers.
#![forbid(unsafe_code)]

pub mod ai;
pub mod command;
pub mod event;
pub mod item;
pub mod map;
pub mod permission;
pub mod placeholder;
pub mod plugin;
pub mod recipe;
pub mod schematic;
pub mod text;
pub mod types;
pub mod virtual_world;
pub mod world;

pub use ai::{GoalSelector, PathfinderGoal};
pub use command::{Command, CommandArg, CommandArgValue, CommandSender};
pub use event::*;
pub use item::ItemStack;
pub use map::MapCanvas;
pub use permission::{
    OpPermissionProvider, PermissionGroup, PermissionManager, PermissionNode, PermissionProvider,
    PermissionUser,
};
pub use placeholder::PlaceholderExpansion;
pub use plugin::{Plugin, PluginMetadata};
pub use recipe::{RecipeRegistry, ShapedRecipe, ShapelessRecipe};
pub use schematic::{CuboidRegion, Schematic};
pub use text::{Component, TextColor, TextSpan, TextStyle};
pub use types::*;
pub use virtual_world::{VirtualAction, VirtualBlock, VirtualEntity};
pub use world::{ChunkBuffer, ChunkGenerator, WorldDescriptor, WorldManager};
