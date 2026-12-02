//! Dynamic Crafting and Recipe Engine (Custom items, shaped/shapeless, furnace).

use crate::item::ItemStack;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShapedRecipe {
    pub id: String,
    pub result: ItemStack,
    pub pattern: Vec<String>,
    pub key: HashMap<char, u32>, // char -> item_id
}

impl ShapedRecipe {
    pub fn new(id: impl Into<String>, result: ItemStack, pattern: Vec<String>) -> Self {
        Self {
            id: id.into(),
            result,
            pattern,
            key: HashMap::new(),
        }
    }

    pub fn set_ingredient(&mut self, symbol: char, item_id: u32) {
        self.key.insert(symbol, item_id);
    }

    /// Match a 3x3 crafting grid of item IDs (0 = empty).
    pub fn matches(&self, grid: &[u32; 9]) -> bool {
        let pattern_height = self.pattern.len();
        if pattern_height == 0 || pattern_height > 3 {
            return false;
        }
        let pattern_width = self.pattern[0].len();
        if pattern_width == 0 || pattern_width > 3 {
            return false;
        }

        for row_offset in 0..=(3 - pattern_height) {
            for col_offset in 0..=(3 - pattern_width) {
                if self.check_subgrid(grid, row_offset, col_offset) {
                    return true;
                }
            }
        }
        false
    }

    fn check_subgrid(&self, grid: &[u32; 9], start_row: usize, start_col: usize) -> bool {
        for row in 0..3 {
            for col in 0..3 {
                let grid_idx = row * 3 + col;
                let actual_item = grid[grid_idx];

                let in_pattern_row = row >= start_row && row < start_row + self.pattern.len();
                let in_pattern_col = col >= start_col && col < start_col + self.pattern[0].len();

                if in_pattern_row && in_pattern_col {
                    let pat_r = row - start_row;
                    let pat_c = col - start_col;
                    let symbol = self.pattern[pat_r].as_bytes()[pat_c] as char;

                    if symbol == ' ' {
                        if actual_item != 0 {
                            return false;
                        }
                    } else {
                        let expected = self.key.get(&symbol).copied().unwrap_or(0);
                        if actual_item != expected {
                            return false;
                        }
                    }
                } else if actual_item != 0 {
                    return false;
                }
            }
        }
        true
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShapelessRecipe {
    pub id: String,
    pub result: ItemStack,
    pub ingredients: Vec<u32>,
}

impl ShapelessRecipe {
    pub fn new(id: impl Into<String>, result: ItemStack, ingredients: Vec<u32>) -> Self {
        Self {
            id: id.into(),
            result,
            ingredients,
        }
    }

    pub fn matches(&self, grid: &[u32]) -> bool {
        let mut actual: Vec<u32> = grid.iter().copied().filter(|&id| id != 0).collect();
        let mut expected = self.ingredients.clone();
        actual.sort_unstable();
        expected.sort_unstable();
        actual == expected
    }
}

/// Dynamic, thread-safe registry of custom server recipes.
#[derive(Debug, Default, Clone)]
pub struct RecipeRegistry {
    shaped: Arc<RwLock<Vec<ShapedRecipe>>>,
    shapeless: Arc<RwLock<Vec<ShapelessRecipe>>>,
}

impl RecipeRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_shaped(&self, recipe: ShapedRecipe) {
        let mut lock = self.shaped.write().unwrap();
        lock.retain(|r| r.id != recipe.id);
        lock.push(recipe);
    }

    pub fn register_shapeless(&self, recipe: ShapelessRecipe) {
        let mut lock = self.shapeless.write().unwrap();
        lock.retain(|r| r.id != recipe.id);
        lock.push(recipe);
    }

    pub fn match_grid(&self, grid: &[u32; 9]) -> Option<ItemStack> {
        // Try shaped
        {
            let shaped = self.shaped.read().unwrap();
            for r in shaped.iter() {
                if r.matches(grid) {
                    return Some(r.result.clone());
                }
            }
        }
        // Try shapeless
        {
            let shapeless = self.shapeless.read().unwrap();
            for r in shapeless.iter() {
                if r.matches(grid) {
                    return Some(r.result.clone());
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_shaped_recipe_matching() {
        let mut recipe = ShapedRecipe::new(
            "custom_sword",
            ItemStack::new(500, 1),
            vec![" D ".to_string(), " D ".to_string(), " S ".to_string()],
        );
        recipe.set_ingredient('D', 10); // Diamond
        recipe.set_ingredient('S', 20); // Stick

        #[rustfmt::skip]
        let correct_grid = [
            0, 10, 0,
            0, 10, 0,
            0, 20, 0,
        ];
        assert!(recipe.matches(&correct_grid));

        #[rustfmt::skip]
        let wrong_grid = [
            0, 10, 0,
            0, 10, 0,
            0, 99, 0,
        ];
        assert!(!recipe.matches(&wrong_grid));
    }

    #[test]
    fn test_shapeless_recipe_matching() {
        let recipe = ShapelessRecipe::new(
            "custom_bread",
            ItemStack::new(600, 1),
            vec![1, 2, 3],
        );
        assert!(recipe.matches(&[3, 0, 1, 2, 0, 0, 0, 0, 0]));
        assert!(!recipe.matches(&[3, 0, 1, 99, 0, 0, 0, 0, 0]));
    }
}
