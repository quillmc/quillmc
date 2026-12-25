//! Map Canvas Graphics API (ImageOnMap, custom mini-maps, animated video).

use serde::{Deserialize, Serialize};

/// 128x128 Pixel Canvas for Minecraft Filled Maps.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapCanvas {
    pub buffer: Vec<u8>,
}

impl Default for MapCanvas {
    fn default() -> Self {
        Self {
            buffer: vec![0u8; 128 * 128],
        }
    }
}

impl MapCanvas {
    pub fn new() -> Self {
        Self::default()
    }

    #[inline]
    pub fn set_pixel(&mut self, x: usize, y: usize, color: u8) {
        if x < 128 && y < 128 {
            self.buffer[y * 128 + x] = color;
        }
    }

    #[inline]
    pub fn get_pixel(&self, x: usize, y: usize) -> u8 {
        if x < 128 && y < 128 {
            self.buffer[y * 128 + x]
        } else {
            0
        }
    }

    pub fn fill(&mut self, color: u8) {
        self.buffer.fill(color);
    }

    pub fn draw_rect(
        &mut self,
        start_x: usize,
        start_y: usize,
        width: usize,
        height: usize,
        color: u8,
    ) {
        let max_x = (start_x + width).min(128);
        let max_y = (start_y + height).min(128);
        for y in start_y..max_y {
            for x in start_x..max_x {
                self.buffer[y * 128 + x] = color;
            }
        }
    }

    pub fn to_vec(&self) -> Vec<u8> {
        self.buffer.to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_map_canvas_drawing() {
        let mut canvas = MapCanvas::new();
        canvas.draw_rect(10, 10, 20, 20, 34);

        assert_eq!(canvas.get_pixel(15, 15), 34);
        assert_eq!(canvas.get_pixel(5, 5), 0);
        assert_eq!(canvas.get_pixel(35, 35), 0);
    }
}
