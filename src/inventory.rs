// Inventario: hotbar 9 slot + selezione

use crate::chunk::BlockType;

pub const HOTBAR_SIZE: usize = 9;

pub struct Inventory {
    pub slots: [BlockType; HOTBAR_SIZE],
    pub selected: usize,
}

impl Inventory {
    pub fn new() -> Self {
        Self {
            slots: [
                BlockType::Stone,
                BlockType::Grass,
                BlockType::Dirt,
                BlockType::Wood,
                BlockType::Stone,
                BlockType::Grass,
                BlockType::Dirt,
                BlockType::Wood,
                BlockType::Stone,
            ],
            selected: 0,
        }
    }

    pub fn selected_block(&self) -> BlockType {
        self.slots[self.selected]
    }

    pub fn select(&mut self, idx: usize) {
        self.selected = idx.clamp(0, HOTBAR_SIZE - 1);
    }

    pub fn next(&mut self) {
        self.selected = (self.selected + 1) % HOTBAR_SIZE;
    }

    pub fn prev(&mut self) {
        self.selected = if self.selected == 0 {
            HOTBAR_SIZE - 1
        } else {
            self.selected - 1
        };
    }
}