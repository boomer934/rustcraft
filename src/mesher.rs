// Meshing: greedy meshing base (face culling)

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

// Genera mesh per un chunk (base: face per voxel, culling facce nascoste)
pub fn mesh_chunk(chunk: &Chunk) -> Mesh {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut vertex_count = 0u32;

    // 6 direzioni: +x, -x, +y, -y, +z, -z
    // Per ogni voxel, genera solo le facce esposte (non adiacenti a block solido)
    for y in 0..CHUNK_SIZE {
        for z in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                let block = chunk.get(x, y, z);
                if block == BlockType::Air {
                    continue;
                }

                let color = block_color(block);

                // +X face (x+1)
                if x + 1 < CHUNK_SIZE && chunk.get(x + 1, y, z) == BlockType::Air {
                    let base = vertex_count;
                    vertices.extend_from_slice(&[
                        Vertex { position: [x as f32 + 1.0, y as f32, z as f32], color },
                        Vertex { position: [x as f32 + 1.0, y as f32 + 1.0, z as f32], color },
                        Vertex { position: [x as f32 + 1.0, y as f32 + 1.0, z as f32 + 1.0], color },
                        Vertex { position: [x as f32 + 1.0, y as f32, z as f32 + 1.0], color },
                    ]);
                    indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
                    vertex_count += 4;
                }

                // -X face (x-1)
                if x > 0 && chunk.get(x - 1, y, z) == BlockType::Air {
                    let base = vertex_count;
                    vertices.extend_from_slice(&[
                        Vertex { position: [x as f32, y as f32, z as f32], color },
                        Vertex { position: [x as f32, y as f32 + 1.0, z as f32], color },
                        Vertex { position: [x as f32, y as f32 + 1.0, z as f32 + 1.0], color },
                        Vertex { position: [x as f32, y as f32, z as f32 + 1.0], color },
                    ]);
                    indices.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
                    vertex_count += 4;
                }

                // +Y face (y+1)
                if y + 1 < CHUNK_SIZE && chunk.get(x, y + 1, z) == BlockType::Air {
                    let base = vertex_count;
                    vertices.extend_from_slice(&[
                        Vertex { position: [x as f32, y as f32 + 1.0, z as f32], color },
                        Vertex { position: [x as f32, y as f32 + 1.0, z as f32 + 1.0], color },
                        Vertex { position: [x as f32 + 1.0, y as f32 + 1.0, z as f32 + 1.0], color },
                        Vertex { position: [x as f32 + 1.0, y as f32 + 1.0, z as f32], color },
                    ]);
                    indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
                    vertex_count += 4;
                }

                // -Y face (y-1)
                if y > 0 && chunk.get(x, y - 1, z) == BlockType::Air {
                    let base = vertex_count;
                    vertices.extend_from_slice(&[
                        Vertex { position: [x as f32, y as f32, z as f32], color },
                        Vertex { position: [x as f32 + 1.0, y as f32, z as f32], color },
                        Vertex { position: [x as f32 + 1.0, y as f32, z as f32 + 1.0], color },
                        Vertex { position: [x as f32, y as f32, z as f32 + 1.0], color },
                    ]);
                    indices.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
                    vertex_count += 4;
                }

                // +Z face (z+1)
                if z + 1 < CHUNK_SIZE && chunk.get(x, y, z + 1) == BlockType::Air {
                    let base = vertex_count;
                    vertices.extend_from_slice(&[
                        Vertex { position: [x as f32, y as f32, z as f32 + 1.0], color },
                        Vertex { position: [x as f32, y as f32 + 1.0, z as f32 + 1.0], color },
                        Vertex { position: [x as f32 + 1.0, y as f32 + 1.0, z as f32 + 1.0], color },
                        Vertex { position: [x as f32 + 1.0, y as f32, z as f32 + 1.0], color },
                    ]);
                    indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
                    vertex_count += 4;
                }

                // -Z face (z-1)
                if z > 0 && chunk.get(x, y, z - 1) == BlockType::Air {
                    let base = vertex_count;
                    vertices.extend_from_slice(&[
                        Vertex { position: [x as f32, y as f32, z as f32], color },
                        Vertex { position: [x as f32 + 1.0, y as f32, z as f32], color },
                        Vertex { position: [x as f32 + 1.0, y as f32 + 1.0, z as f32], color },
                        Vertex { position: [x as f32, y as f32 + 1.0, z as f32], color },
                    ]);
                    indices.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
                    vertex_count += 4;
                }
            }
        }
    }

    Mesh { vertices, indices }
}