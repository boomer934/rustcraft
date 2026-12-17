// Inventario: hotbar 9 slot con stack di item (blocchi + cibo)

use crate::chunk::BlockType;

pub const HOTBAR_SIZE: usize = 9;
pub const MAX_STACK: u32 = 64;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Item {
    Stone,
    Grass,
    Dirt,
    Wood,
    Torch,
    Porkchop,
    Planks,
    Stick,
    CraftingTable,
    Sand,
    Charcoal,
    CookedPorkchop,
    Glass,
    Furnace,
}

impl Item {
    // Blocco corrispondente (None = cibo, non posizionabile)
    pub fn block(self) -> Option<BlockType> {
        match self {
            Item::Stone => Some(BlockType::Stone),
            Item::Grass => Some(BlockType::Grass),
            Item::Dirt => Some(BlockType::Dirt),
            Item::Wood => Some(BlockType::Wood),
            Item::Torch => Some(BlockType::Torch),
            Item::Porkchop => None,
            Item::Planks => Some(BlockType::Planks),
            Item::Stick => None, // non posizionabile
            Item::CraftingTable => Some(BlockType::CraftingTable),
            Item::Sand => Some(BlockType::Sand),
            Item::Charcoal => None, // fuel, non posizionabile
            Item::CookedPorkchop => None,
            Item::Glass => Some(BlockType::Glass),
            Item::Furnace => Some(BlockType::Furnace),
        }
    }

    pub fn is_food(self) -> bool {
        matches!(self, Item::Porkchop | Item::CookedPorkchop)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemStack {
    pub item: Item,
    pub count: u32,
}

pub struct Inventory {
    pub slots: [Option<ItemStack>; HOTBAR_SIZE],
    pub selected: usize,
}

impl Inventory {
    pub fn new() -> Self {
        let mk = |item: Item| Some(ItemStack { item, count: MAX_STACK });
        Self {
            slots: [
                mk(Item::Stone),
                mk(Item::Grass),
                mk(Item::Dirt),
                mk(Item::Wood),
                mk(Item::Stone),
                mk(Item::Grass),
                mk(Item::Dirt),
                mk(Item::Wood),
                mk(Item::Torch),
            ],
            selected: 0,
        }
    }

    pub fn selected_stack(&self) -> Option<&ItemStack> {
        self.slots[self.selected].as_ref()
    }

    // Aggiunge un item: completa uno stack esistente, poi slot libero. false se inventario pieno
    pub fn add(&mut self, item: Item, count: u32) -> bool {
        for slot in self.slots.iter_mut() {
            if let Some(s) = slot {
                if s.item == item && s.count < MAX_STACK {
                    s.count = (s.count + count).min(MAX_STACK);
                    return true;
                }
            }
        }
        for slot in self.slots.iter_mut() {
            if slot.is_none() {
                *slot = Some(ItemStack { item, count });
                return true;
            }
        }
        false
    }

    // Consuma n unita dello slot selezionato (mangio / posiziona blocco)
    pub fn consume_selected(&mut self, n: u32) {
        if let Some(s) = &mut self.slots[self.selected] {
            s.count = s.count.saturating_sub(n);
            if s.count == 0 {
                self.slots[self.selected] = None;
            }
        }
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