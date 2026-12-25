//! Multi-World Management and Custom Chunk Generator SPI (Multiverse & Terra).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

/// 16x384x16 chunk voxel buffer for custom chunk generators.
pub struct ChunkBuffer {
    pub blocks: Box<[u32; 16 * 384 * 16]>,
}

impl Default for ChunkBuffer {
    fn default() -> Self {
        Self {
            blocks: vec![0u32; 16 * 384 * 16]
                .into_boxed_slice()
                .try_into()
                .unwrap(),
        }
    }
}

impl ChunkBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    #[inline]
    pub fn set_block(&mut self, x: usize, y: usize, z: usize, state_id: u32) {
        if x < 16 && y < 384 && z < 16 {
            let idx = (y * 16 + z) * 16 + x;
            self.blocks[idx] = state_id;
        }
    }

    #[inline]
    pub fn get_block(&self, x: usize, y: usize, z: usize) -> u32 {
        if x < 16 && y < 384 && z < 16 {
            let idx = (y * 16 + z) * 16 + x;
            self.blocks[idx]
        } else {
            0
        }
    }
}

/// SPI for custom procedural world and terrain generators (Terra / Iris / RealisticWorldGenerator).
pub trait ChunkGenerator: Send + Sync {
    /// Generate base terrain noise and rock/water strata for chunk at (chunk_x, chunk_z).
    fn generate_terrain(&self, chunk_x: i32, chunk_z: i32, buffer: &mut ChunkBuffer);

    /// Decorate chunk with foliage, structures, ores.
    fn decorate(&self, _chunk_x: i32, _chunk_z: i32, _buffer: &mut ChunkBuffer) {}
}

/// Multi-world descriptor configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldDescriptor {
    pub name: String,
    pub dimension_type: String, // "minecraft:overworld", "minecraft:the_nether", "minecraft:the_end"
    pub seed: u64,
    pub generator_name: Option<String>,
}

/// Thread-safe Multi-world and Generator manager.
#[derive(Default, Clone)]
pub struct WorldManager {
    worlds: Arc<RwLock<HashMap<String, WorldDescriptor>>>,
    generators: Arc<RwLock<HashMap<String, Arc<dyn ChunkGenerator>>>>,
}

impl WorldManager {
    pub fn new() -> Self {
        let mgr = Self::default();
        // Register default world
        mgr.register_world(WorldDescriptor {
            name: "world".to_string(),
            dimension_type: "minecraft:overworld".to_string(),
            seed: 0,
            generator_name: None,
        });
        mgr
    }

    pub fn register_world(&self, descriptor: WorldDescriptor) {
        self.worlds
            .write()
            .unwrap()
            .insert(descriptor.name.clone(), descriptor);
    }

    pub fn get_world(&self, name: &str) -> Option<WorldDescriptor> {
        self.worlds.read().unwrap().get(name).cloned()
    }

    pub fn list_worlds(&self) -> Vec<String> {
        self.worlds.read().unwrap().keys().cloned().collect()
    }

    pub fn register_generator(&self, name: impl Into<String>, generator: Arc<dyn ChunkGenerator>) {
        self.generators
            .write()
            .unwrap()
            .insert(name.into(), generator);
    }

    pub fn get_generator(&self, name: &str) -> Option<Arc<dyn ChunkGenerator>> {
        self.generators.read().unwrap().get(name).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FlatGrassGenerator;
    impl ChunkGenerator for FlatGrassGenerator {
        fn generate_terrain(&self, _chunk_x: i32, _chunk_z: i32, buffer: &mut ChunkBuffer) {
            for x in 0..16 {
                for z in 0..16 {
                    buffer.set_block(x, 0, z, 1); // Bedrock
                    buffer.set_block(x, 1, z, 2); // Dirt
                    buffer.set_block(x, 2, z, 3); // Grass Block
                }
            }
        }
    }

    #[test]
    fn test_chunk_generator_buffer() {
        let generator = FlatGrassGenerator;
        let mut buffer = ChunkBuffer::new();
        generator.generate_terrain(0, 0, &mut buffer);

        assert_eq!(buffer.get_block(0, 0, 0), 1);
        assert_eq!(buffer.get_block(5, 1, 5), 2);
        assert_eq!(buffer.get_block(15, 2, 15), 3);
        assert_eq!(buffer.get_block(0, 3, 0), 0);
    }

    #[test]
    fn test_multiworld_registry() {
        let mgr = WorldManager::new();
        mgr.register_world(WorldDescriptor {
            name: "arena_pvp".to_string(),
            dimension_type: "minecraft:the_end".to_string(),
            seed: 1337,
            generator_name: Some("FlatGrass".to_string()),
        });

        let world = mgr.get_world("arena_pvp").expect("world exists");
        assert_eq!(world.dimension_type, "minecraft:the_end");
        assert_eq!(world.seed, 1337);
        assert_eq!(mgr.list_worlds().len(), 2);
    }
}
