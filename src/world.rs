// World: chunk map + generazione

use crate::chunk::{Chunk, CHUNK_SIZE};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ChunkPos(pub i32, pub i32); // (cx, cz)

pub struct World {
    pub chunks: HashMap<ChunkPos, Chunk>,
}

impl World {
    pub fn new() -> Self {
        Self {
            chunks: HashMap::new(),
        }
    }

    pub fn get_or_generate(&mut self, cx: i32, cz: i32) -> &mut Chunk {
        let pos = ChunkPos(cx, cz);
        self.chunks.entry(pos).or_insert_with(|| {
            let mut chunk = Chunk::new();
            chunk.generate_flat();
            chunk
        })
    }

    pub fn get(&self, cx: i32, cz: i32) -> Option<&Chunk> {
        self.chunks.get(&ChunkPos(cx, cz))
    }

    pub fn get_mut(&mut self, cx: i32, cz: i32) -> Option<&mut Chunk> {
        self.chunks.get_mut(&ChunkPos(cx, cz))
    }

    // Genera chunks in un radius attorno a (px, pz) in coordinate mondo
    pub fn ensure_loaded(&mut self, px: f32, pz: f32, radius: i32) {
        let cx = (px / CHUNK_SIZE as f32).floor() as i32;
        let cz = (pz / CHUNK_SIZE as f32).floor() as i32;

        for dx in -radius..=radius {
            for dz in -radius..=radius {
                self.get_or_generate(cx + dx, cz + dz);
            }
        }
    }
}