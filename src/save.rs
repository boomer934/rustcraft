// Salvataggio/caricamento mondo: bincode su file (slot singolo)

use crate::chunk::{BlockType, Chunk, CHUNK_AREA};
use crate::inventory::{Inventory, Item, ItemStack, HOTBAR_SIZE, MAX_STACK};
use crate::survival::Survival;
use crate::world::{ChunkPos, World};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const SAVE_VERSION: u32 = 1;
pub const SAVE_PATH: &str = "saves/world.rustcraft";

// Un chunk serializzato: coordinate + blocchi/luce come byte flat
#[derive(Serialize, Deserialize)]
pub struct ChunkSave {
    pub cx: i32,
    pub cz: i32,
    pub blocks: Vec<u8>, // CHUNK_AREA elementi, BlockType::as_u8
    pub light: Vec<u8>,  // CHUNK_AREA elementi
}

// Stato completo del mondo al momento del salvataggio
#[derive(Serialize, Deserialize)]
pub struct SaveData {
    pub version: u32,
    pub chunks: Vec<ChunkSave>,
    pub torches: Vec<(i32, i32, i32)>,
    pub player_pos: [f32; 3],
    pub cam_yaw: f32,
    pub cam_pitch: f32,
    pub spawn: [f32; 3],
    pub world_time: f32,
    pub health: f32,
    pub hunger: f32,
    pub slots: Vec<(u8, u32)>, // (item id, count); id 255 = slot vuoto
    pub selected: usize,
}

// Item -> id numerico (1..5 allineati a BlockType, 6 = Porkchop, 7+ = item non-blocco/sand)
fn item_to_id(item: Item) -> u8 {
    match item {
        Item::Stone => 1,
        Item::Grass => 2,
        Item::Dirt => 3,
        Item::Wood => 4,
        Item::Torch => 5,
        Item::Porkchop => 6,
        Item::Planks => 7,
        Item::Stick => 8,
        Item::CraftingTable => 9,
        Item::Sand => 10,
    }
}

fn item_from_id(id: u8) -> Option<Item> {
    match id {
        1 => Some(Item::Stone),
        2 => Some(Item::Grass),
        3 => Some(Item::Dirt),
        4 => Some(Item::Wood),
        5 => Some(Item::Torch),
        6 => Some(Item::Porkchop),
        7 => Some(Item::Planks),
        8 => Some(Item::Stick),
        9 => Some(Item::CraftingTable),
        10 => Some(Item::Sand),
        _ => None, // 255 e altri: slot vuoto
    }
}

// Raccoglie lo stato corrente in un SaveData
pub fn collect_save(
    world: &World,
    player_pos: [f32; 3],
    cam_yaw: f32,
    cam_pitch: f32,
    spawn: [f32; 3],
    world_time: f32,
    survival: &Survival,
    inventory: &Inventory,
) -> SaveData {
    let chunks = world
        .chunks
        .iter()
        .map(|(pos, chunk)| ChunkSave {
            cx: pos.0,
            cz: pos.1,
            blocks: chunk.blocks.iter().map(|b| b.as_u8()).collect(),
            light: chunk.block_light.to_vec(),
        })
        .collect();
    let slots = inventory
        .slots
        .iter()
        .map(|s| match s {
            Some(st) => (item_to_id(st.item), st.count),
            None => (255, 0),
        })
        .collect();
    SaveData {
        version: SAVE_VERSION,
        chunks,
        torches: world.torches.clone(),
        player_pos,
        cam_yaw,
        cam_pitch,
        spawn,
        world_time,
        health: survival.health,
        hunger: survival.hunger,
        slots,
        selected: inventory.selected,
    }
}

impl SaveData {
    // Sostituisce i chunk del mondo con quelli salvati (lista torce inclusa).
    // Le lunghezze sono gia' validate da read_save: indicizzazione sicura.
    pub fn apply(self, world: &mut World) {
        world.chunks.clear();
        for cs in self.chunks {
            let chunk = Chunk {
                blocks: Box::new(std::array::from_fn(|i| BlockType::from_u8(cs.blocks[i]))),
                block_light: Box::new(std::array::from_fn(|i| cs.light[i])),
                dirty: true,
            };
            world.chunks.insert(ChunkPos(cs.cx, cs.cz), chunk);
        }
        world.torches = self.torches;
    }

    // Applica inventario/sopravvivenza (borrow: chiamabile prima di apply())
    pub fn apply_stats(&self, inventory: &mut Inventory, survival: &mut Survival) {
        for (i, (id, count)) in self.slots.iter().copied().enumerate().take(HOTBAR_SIZE) {
            inventory.slots[i] = item_from_id(id).map(|item| ItemStack {
                item,
                count: count.min(MAX_STACK),
            });
        }
        survival.health = self.health;
        survival.hunger = self.hunger;
        survival.dead = self.health <= 0.0;
    }
}

pub fn write_save(path: impl AsRef<Path>, data: &SaveData) -> std::io::Result<()> {
    let p = path.as_ref();
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(p, bincode::serialize(data).expect("serialize save"))
}

// None se il file non esiste, corrotto, vecchio o con chunk di lunghezza sbagliata
pub fn read_save(path: impl AsRef<Path>) -> Option<SaveData> {
    let bytes = std::fs::read(path).ok()?;
    let data: SaveData = bincode::deserialize(&bytes).ok()?;
    if data.version != SAVE_VERSION {
        return None;
    }
    if data
        .chunks
        .iter()
        .any(|c| c.blocks.len() != CHUNK_AREA || c.light.len() != CHUNK_AREA)
    {
        return None;
    }
    Some(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_load_roundtrip() {
        let mut world = World::new();
        world.chunks.insert(ChunkPos(0, 0), Chunk::new());
        world.chunks.insert(ChunkPos(1, 0), Chunk::new());
        world.get_mut(0, 0).unwrap().set(3, 4, 5, BlockType::Stone);
        world.get_mut(1, 0).unwrap().set(2, 6, 7, BlockType::Torch);
        world.place_torch(18, 6, 7); // world coords = chunk (1,0) locale (2,6,7)
        let mut inv = Inventory::new();
        inv.slots[8] = None; // libera uno slot (quelli di default sono pieni a 64)
        inv.add(Item::Porkchop, 3);
        let mut surv = Survival::new();
        surv.health = 15.5; // valore distinto dal default per verificare il roundtrip
        let data = collect_save(
            &world,
            [8.0, 5.0, 8.0],
            30.0,
            -10.0,
            [8.0, 6.0, 8.0],
            123.0,
            &surv,
            &inv,
        );

        let path = std::env::temp_dir().join("rustcraft_test_roundtrip.rustcraft");
        write_save(&path, &data).unwrap();
        let loaded = read_save(&path).unwrap();
        std::fs::remove_file(&path).ok();

        assert_eq!(loaded.version, SAVE_VERSION);
        assert_eq!(loaded.player_pos, [8.0, 5.0, 8.0]);
        assert_eq!(loaded.world_time, 123.0);
        assert_eq!(loaded.torches, vec![(18, 6, 7)]);

        let mut w2 = World::new();
        let mut inv2 = Inventory::new();
        let mut surv2 = Survival::new();
        // Porkchop aggiunto in un slot libero (gli slot di default sono pieni a 64)
        loaded.apply_stats(&mut inv2, &mut surv2);
        loaded.apply(&mut w2); // consumo finale di loaded
        assert_eq!(w2.chunks.len(), 2);
        assert_eq!(w2.get(0, 0).unwrap().get(3, 4, 5), BlockType::Stone);
        assert_eq!(w2.get(1, 0).unwrap().get(2, 6, 7), BlockType::Torch);
        assert_eq!(w2.torches, vec![(18, 6, 7)]);

        assert!(inv2
            .slots
            .iter()
            .flatten()
            .any(|s| s.item == Item::Porkchop && s.count == 3));
        assert_eq!(surv2.health, 15.5);
        assert!(!surv2.dead);
    }

    #[test]
    fn read_missing_file_is_none() {
        let path = std::env::temp_dir().join("rustcraft_test_mancante.rustcraft");
        std::fs::remove_file(&path).ok();
        assert!(read_save(&path).is_none());
    }
}