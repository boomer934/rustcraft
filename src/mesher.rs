// Meshing: face culling + sky light per colonna

use crate::chunk::{BlockType, Chunk, CHUNK_SIZE};

#[derive(Clone, Copy)]
pub struct Vertex {
    pub position: [f32; 3],
    pub color: [f32; 3],
}

#[derive(Clone)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

// Colori base per block type (placeholder, texture pack in fase 2)
pub fn block_color(block: BlockType) -> [f32; 3] {
    match block {
        BlockType::Air => [0.0, 0.0, 0.0],
        BlockType::Stone => [0.5, 0.5, 0.5],
        BlockType::Grass => [0.2, 0.8, 0.2],
        BlockType::Dirt => [0.6, 0.4, 0.2],
        BlockType::Wood => [0.8, 0.6, 0.3],
    }
}

// Fattore luce per le facce in ombra (sottoterra)
const SHADE_DARK: f32 = 0.45;

// Sky light: un voxel e' illuminato se nella stessa colonna non c'e'
// blocco solido sopra di lui (la luce del sole scende giu' fino ai solidi)
fn is_lit(chunk: &Chunk, x: usize, y: usize, z: usize) -> bool {
    for yy in (y + 1)..CHUNK_SIZE {
        if chunk.get(x, yy, z) != BlockType::Air {
            return false;
        }
    }
    true
}

// Genera mesh per un chunk (face culling + luce per faccia)
pub fn mesh_chunk(chunk: &Chunk) -> Mesh {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut vertex_count = 0u32;

    // Colore della faccia: base * fattore luce (1 se il voxel adiacente e' illuminato)
    let face_color = |base: [f32; 3], nx: usize, ny: usize, nz: usize| -> [f32; 3] {
        let f = if is_lit(chunk, nx, ny, nz) { 1.0 } else { SHADE_DARK };
        [base[0] * f, base[1] * f, base[2] * f]
    };

    // 6 direzioni: +x, -x, +y, -y, +z, -z
    // Per ogni voxel, genera solo le facce esposte (non adiacenti a block solido)
    for y in 0..CHUNK_SIZE {
        for z in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                let block = chunk.get(x, y, z);
                if block == BlockType::Air {
                    continue;
                }

                let base = block_color(block);

                // +X face (x+1)
                if x + 1 < CHUNK_SIZE && chunk.get(x + 1, y, z) == BlockType::Air {
                    let color = face_color(base, x + 1, y, z);
                    let base_i = vertex_count;
                    vertices.extend_from_slice(&[
                        Vertex { position: [x as f32 + 1.0, y as f32, z as f32], color },
                        Vertex { position: [x as f32 + 1.0, y as f32 + 1.0, z as f32], color },
                        Vertex { position: [x as f32 + 1.0, y as f32 + 1.0, z as f32 + 1.0], color },
                        Vertex { position: [x as f32 + 1.0, y as f32, z as f32 + 1.0], color },
                    ]);
                    indices.extend_from_slice(&[base_i, base_i + 1, base_i + 2, base_i, base_i + 2, base_i + 3]);
                    vertex_count += 4;
                }

                // -X face (x-1)
                if x > 0 && chunk.get(x - 1, y, z) == BlockType::Air {
                    let color = face_color(base, x - 1, y, z);
                    let base_i = vertex_count;
                    vertices.extend_from_slice(&[
                        Vertex { position: [x as f32, y as f32, z as f32], color },
                        Vertex { position: [x as f32, y as f32 + 1.0, z as f32], color },
                        Vertex { position: [x as f32, y as f32 + 1.0, z as f32 + 1.0], color },
                        Vertex { position: [x as f32, y as f32, z as f32 + 1.0], color },
                    ]);
                    indices.extend_from_slice(&[base_i, base_i + 2, base_i + 1, base_i, base_i + 3, base_i + 2]);
                    vertex_count += 4;
                }

                // +Y face (y+1)
                if y + 1 < CHUNK_SIZE && chunk.get(x, y + 1, z) == BlockType::Air {
                    let color = face_color(base, x, y + 1, z);
                    let base_i = vertex_count;
                    vertices.extend_from_slice(&[
                        Vertex { position: [x as f32, y as f32 + 1.0, z as f32], color },
                        Vertex { position: [x as f32, y as f32 + 1.0, z as f32 + 1.0], color },
                        Vertex { position: [x as f32 + 1.0, y as f32 + 1.0, z as f32 + 1.0], color },
                        Vertex { position: [x as f32 + 1.0, y as f32 + 1.0, z as f32], color },
                    ]);
                    indices.extend_from_slice(&[base_i, base_i + 1, base_i + 2, base_i, base_i + 2, base_i + 3]);
                    vertex_count += 4;
                }

                // -Y face (y-1)
                if y > 0 && chunk.get(x, y - 1, z) == BlockType::Air {
                    let color = face_color(base, x, y - 1, z);
                    let base_i = vertex_count;
                    vertices.extend_from_slice(&[
                        Vertex { position: [x as f32, y as f32, z as f32], color },
                        Vertex { position: [x as f32 + 1.0, y as f32, z as f32], color },
                        Vertex { position: [x as f32 + 1.0, y as f32, z as f32 + 1.0], color },
                        Vertex { position: [x as f32, y as f32, z as f32 + 1.0], color },
                    ]);
                    indices.extend_from_slice(&[base_i, base_i + 1, base_i + 2, base_i, base_i + 2, base_i + 3]);
                    vertex_count += 4;
                }

                // +Z face (z+1)
                if z + 1 < CHUNK_SIZE && chunk.get(x, y, z + 1) == BlockType::Air {
                    let color = face_color(base, x, y, z + 1);
                    let base_i = vertex_count;
                    vertices.extend_from_slice(&[
                        Vertex { position: [x as f32, y as f32, z as f32 + 1.0], color },
                        Vertex { position: [x as f32 + 1.0, y as f32, z as f32 + 1.0], color },
                        Vertex { position: [x as f32 + 1.0, y as f32 + 1.0, z as f32 + 1.0], color },
                        Vertex { position: [x as f32, y as f32 + 1.0, z as f32 + 1.0], color },
                    ]);
                    indices.extend_from_slice(&[base_i, base_i + 1, base_i + 2, base_i, base_i + 2, base_i + 3]);
                    vertex_count += 4;
                }

                // -Z face (z-1)
                if z > 0 && chunk.get(x, y, z - 1) == BlockType::Air {
                    let color = face_color(base, x, y, z - 1);
                    let base_i = vertex_count;
                    vertices.extend_from_slice(&[
                        Vertex { position: [x as f32, y as f32, z as f32], color },
                        Vertex { position: [x as f32 + 1.0, y as f32, z as f32], color },
                        Vertex { position: [x as f32 + 1.0, y as f32 + 1.0, z as f32], color },
                        Vertex { position: [x as f32, y as f32 + 1.0, z as f32], color },
                    ]);
                    indices.extend_from_slice(&[base_i, base_i + 1, base_i + 2, base_i, base_i + 2, base_i + 3]);
                    vertex_count += 4;
                }
            }
        }
    }

    Mesh { vertices, indices }
}