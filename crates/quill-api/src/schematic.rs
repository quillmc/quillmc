//! WorldEdit/FAWE-style Schematic and batch block engine.

use crate::types::BlockPos;
use serde::{Deserialize, Serialize};

/// A 3D rectangular cuboid region between two corners.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CuboidRegion {
    pub min: BlockPos,
    pub max: BlockPos,
}

impl CuboidRegion {
    pub fn new(pos1: BlockPos, pos2: BlockPos) -> Self {
        Self {
            min: BlockPos::new(
                pos1.x.min(pos2.x),
                pos1.y.min(pos2.y),
                pos1.z.min(pos2.z),
            ),
            max: BlockPos::new(
                pos1.x.max(pos2.x),
                pos1.y.max(pos2.y),
                pos1.z.max(pos2.z),
            ),
        }
    }

    #[inline]
    pub fn width_x(&self) -> i32 {
        self.max.x - self.min.x + 1
    }

    #[inline]
    pub fn height_y(&self) -> i32 {
        self.max.y - self.min.y + 1
    }

    #[inline]
    pub fn length_z(&self) -> i32 {
        self.max.z - self.min.z + 1
    }

    #[inline]
    pub fn volume(&self) -> usize {
        (self.width_x() as usize) * (self.height_y() as usize) * (self.length_z() as usize)
    }

    #[inline]
    pub fn contains(&self, pos: BlockPos) -> bool {
        pos.x >= self.min.x
            && pos.x <= self.max.x
            && pos.y >= self.min.y
            && pos.y <= self.max.y
            && pos.z >= self.min.z
            && pos.z <= self.max.z
    }

    /// Fast generator of all block coordinates within this cuboid.
    pub fn iter_blocks(&self) -> impl Iterator<Item = BlockPos> {
        let min = self.min;
        let max = self.max;
        (min.y..=max.y).flat_map(move |y| {
            (min.z..=max.z).flat_map(move |z| {
                (min.x..=max.x).map(move |x| BlockPos::new(x, y, z))
            })
        })
    }
}

/// A serialized 3D structure / schematic block clipboard.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Schematic {
    pub width: u32,
    pub height: u32,
    pub length: u32,
    pub blocks: Vec<u32>, // block state ids, indexed as (y * length + z) * width + x
}

impl Schematic {
    pub fn new(width: u32, height: u32, length: u32) -> Self {
        let size = (width * height * length) as usize;
        Self {
            width,
            height,
            length,
            blocks: vec![0; size],
        }
    }

    #[inline]
    fn index_of(&self, x: u32, y: u32, z: u32) -> Option<usize> {
        if x < self.width && y < self.height && z < self.length {
            Some(((y * self.length + z) * self.width + x) as usize)
        } else {
            None
        }
    }

    pub fn set_block(&mut self, x: u32, y: u32, z: u32, state_id: u32) {
        if let Some(idx) = self.index_of(x, y, z) {
            self.blocks[idx] = state_id;
        }
    }

    pub fn get_block(&self, x: u32, y: u32, z: u32) -> Option<u32> {
        let idx = self.index_of(x, y, z)?;
        Some(self.blocks[idx])
    }

    /// Convert clipboard to a batch of world block updates anchored at `origin`.
    pub fn to_batch(&self, origin: BlockPos) -> Vec<(BlockPos, u32)> {
        let mut batch = Vec::with_capacity(self.blocks.len());
        for y in 0..self.height {
            for z in 0..self.length {
                for x in 0..self.width {
                    if let Some(idx) = self.index_of(x, y, z) {
                        let state = self.blocks[idx];
                        batch.push((
                            BlockPos::new(
                                origin.x + x as i32,
                                origin.y + y as i32,
                                origin.z + z as i32,
                            ),
                            state,
                        ));
                    }
                }
            }
        }
        batch
    }

    /// Quick generation of //set or //fill batch
    pub fn fill_region(region: &CuboidRegion, block_state_id: u32) -> Vec<(BlockPos, u32)> {
        let mut batch = Vec::with_capacity(region.volume());
        for pos in region.iter_blocks() {
            batch.push((pos, block_state_id));
        }
        batch
    }

    /// Quick generation of //replace batch
    pub fn replace_in_region(
        region: &CuboidRegion,
        current_blocks: impl Fn(BlockPos) -> u32,
        from_state: u32,
        to_state: u32,
    ) -> Vec<(BlockPos, u32)> {
        let mut batch = Vec::new();
        for pos in region.iter_blocks() {
            if current_blocks(pos) == from_state {
                batch.push((pos, to_state));
            }
        }
        batch
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cuboid_region() {
        let reg = CuboidRegion::new(BlockPos::new(10, 64, 10), BlockPos::new(12, 65, 11));
        assert_eq!(reg.width_x(), 3);
        assert_eq!(reg.height_y(), 2);
        assert_eq!(reg.length_z(), 2);
        assert_eq!(reg.volume(), 12);

        let blocks: Vec<_> = reg.iter_blocks().collect();
        assert_eq!(blocks.len(), 12);
        assert!(reg.contains(BlockPos::new(11, 64, 11)));
        assert!(!reg.contains(BlockPos::new(13, 64, 11)));
    }

    #[test]
    fn test_schematic_paste() {
        let mut schem = Schematic::new(2, 2, 2);
        schem.set_block(0, 0, 0, 42);
        schem.set_block(1, 1, 1, 99);

        let batch = schem.to_batch(BlockPos::new(100, 64, 100));
        assert_eq!(batch.len(), 8);

        let b0 = batch.iter().find(|(p, _)| *p == BlockPos::new(100, 64, 100)).unwrap();
        assert_eq!(b0.1, 42);

        let b1 = batch.iter().find(|(p, _)| *p == BlockPos::new(101, 65, 101)).unwrap();
        assert_eq!(b1.1, 99);
    }
}
