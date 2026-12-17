// World: chunk map + generazione terreno con noise

use crate::chunk::{BlockType, Chunk, CHUNK_SIZE};
use noise::{NoiseFn, Simplex};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ChunkPos(pub i32, pub i32); // (cx, cz)

pub struct World {
    pub chunks: HashMap<ChunkPos, Chunk>,
    simplex: Simplex,
}

impl World {
    pub fn new() -> Self {
        Self {
            chunks: HashMap::new(),
            simplex: Simplex::new(1337),
        }
    }

    // Altezza del terreno in coordinate mondo (due ottave: collane + dettagli)
    fn terrain_height(&self, wx: i32, wz: i32) -> i32 {
        let h = self.simplex.get([wx as f64 / 64.0, wz as f64 / 64.0]) * 8.0
            + self.simplex.get([wx as f64 / 16.0, wz as f64 / 16.0]) * 3.0;
        (3.0 + h).clamp(1.0, 15.0) as i32
    }

    // Genera un chunk collinare: herba in superficie, dirt sotto, stone in profondita
    fn generate_terrain(&self, cx: i32, cz: i32) -> Chunk {
        let mut chunk = Chunk::new();
        for x in 0..CHUNK_SIZE {
            for z in 0..CHUNK_SIZE {
                let wx = cx * CHUNK_SIZE as i32 + x as i32;
                let wz = cz * CHUNK_SIZE as i32 + z as i32;
                let h = self.terrain_height(wx, wz) as usize;
                for y in 0..CHUNK_SIZE {
                    let block = if y > h {
                        BlockType::Air
                    } else if y == h {
                        BlockType::Grass
                    } else if y + 3 >= h {
                        BlockType::Dirt
                    } else {
                        BlockType::Stone
                    };
                    chunk.blocks[Chunk::index(x, y, z)] = block;
                }
            }
        }
        chunk.dirty = false; // appena generato
        chunk
    }

    pub fn get_or_generate(&mut self, cx: i32, cz: i32) -> &mut Chunk {
        let pos = ChunkPos(cx, cz);
        if !self.chunks.contains_key(&pos) {
            let chunk = self.generate_terrain(cx, cz);
            self.chunks.insert(pos, chunk);
        }
        self.chunks.get_mut(&pos).unwrap()
    }

    // Altezza della superficie (primo blocco solido scendendo) in coordinate mondo
    pub fn surface_height(&self, wx: f32, wz: f32) -> i32 {
        let cx = (wx / CHUNK_SIZE as f32).floor() as i32;
        let cz = (wz / CHUNK_SIZE as f32).floor() as i32;
        if let Some(chunk) = self.get(cx, cz) {
            let lx = (wx - cx as f32 * CHUNK_SIZE as f32) as usize;
            let lz = (wz - cz as f32 * CHUNK_SIZE as f32) as usize;
            for y in (0..CHUNK_SIZE).rev() {
                if chunk.get(lx, y, lz) != BlockType::Air {
                    return y as i32;
                }
            }
        }
        2 // fallback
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