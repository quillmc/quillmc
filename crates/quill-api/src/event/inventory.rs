//! Inventory-related events mirroring Paper/Bukkit's `org.bukkit.event.inventory.*`.

use crate::event::{Cancellable, Event};
use crate::item::ItemStack;
use crate::types::{BlockPos, ClickType, InventoryType, PlayerRef};

#[derive(Debug, Clone)]
pub struct InventoryClickEvent {
    pub player: PlayerRef,
    pub container_id: i32,
    pub slot: i16,
    pub button: i8,
    pub click_type: i32,
    pub cursor: Option<ItemStack>,
    pub current_item: Option<ItemStack>,
    pub cancelled: bool,
}

impl Event for InventoryClickEvent {
    fn name(&self) -> &'static str {
        "InventoryClickEvent"
    }
}

impl Cancellable for InventoryClickEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct InventoryCloseEvent {
    pub player: PlayerRef,
    pub container_id: i32,
}

impl Event for InventoryCloseEvent {
    fn name(&self) -> &'static str {
        "InventoryCloseEvent"
    }
}

#[derive(Debug, Clone)]
pub struct InventoryOpenEvent {
    pub player: PlayerRef,
    pub container_id: i32,
    pub inventory_type: InventoryType,
    pub title: Option<String>,
    pub cancelled: bool,
}

impl Event for InventoryOpenEvent {
    fn name(&self) -> &'static str {
        "InventoryOpenEvent"
    }
}

impl Cancellable for InventoryOpenEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct InventoryDragEvent {
    pub player: PlayerRef,
    pub container_id: i32,
    pub slots: Vec<i16>,
    pub new_items: Vec<ItemStack>,
    pub cursor: Option<ItemStack>,
    pub cancelled: bool,
}

impl Event for InventoryDragEvent {
    fn name(&self) -> &'static str {
        "InventoryDragEvent"
    }
}

impl Cancellable for InventoryDragEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct CraftItemEvent {
    pub player: PlayerRef,
    pub recipe_id: Option<String>,
    pub result: ItemStack,
    pub click_type: ClickType,
    pub cancelled: bool,
}

impl Event for CraftItemEvent {
    fn name(&self) -> &'static str {
        "CraftItemEvent"
    }
}

impl Cancellable for CraftItemEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct PrepareItemCraftEvent {
    pub player: PlayerRef,
    pub recipe_id: Option<String>,
    pub result: Option<ItemStack>,
}

impl Event for PrepareItemCraftEvent {
    fn name(&self) -> &'static str {
        "PrepareItemCraftEvent"
    }
}

#[derive(Debug, Clone)]
pub struct FurnaceSmeltEvent {
    pub pos: BlockPos,
    pub source: ItemStack,
    pub result: ItemStack,
    pub cancelled: bool,
}

impl Event for FurnaceSmeltEvent {
    fn name(&self) -> &'static str {
        "FurnaceSmeltEvent"
    }
}

impl Cancellable for FurnaceSmeltEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct FurnaceBurnEvent {
    pub pos: BlockPos,
    pub fuel: ItemStack,
    pub burn_time: i32,
    pub cancelled: bool,
}

impl Event for FurnaceBurnEvent {
    fn name(&self) -> &'static str {
        "FurnaceBurnEvent"
    }
}

impl Cancellable for FurnaceBurnEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct BrewEvent {
    pub pos: BlockPos,
    pub cancelled: bool,
}

impl Event for BrewEvent {
    fn name(&self) -> &'static str {
        "BrewEvent"
    }
}

impl Cancellable for BrewEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

#[derive(Debug, Clone)]
pub struct EnchantItemEvent {
    pub player: PlayerRef,
    pub item: ItemStack,
    pub exp_level_cost: i32,
    pub button: i32,
    pub cancelled: bool,
}

impl Event for EnchantItemEvent {
    fn name(&self) -> &'static str {
        "EnchantItemEvent"
    }
}

impl Cancellable for EnchantItemEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}
