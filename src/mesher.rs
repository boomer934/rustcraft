// Meshing: face culling + sky light per colonna + block light (torce)

use crate::chunk::{BlockType, Chunk, CHUNK_SIZE};
use crate::world::World;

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
        BlockType::Torch => [0.95, 0.8, 0.25],
        BlockType::Leaves => [0.2, 0.55, 0.15],
        BlockType::Planks => [0.72, 0.52, 0.28],
        BlockType::CraftingTable => [0.6, 0.42, 0.22],
        BlockType::Sand => [0.85, 0.75, 0.45],
        BlockType::Furnace => [0.4, 0.4, 0.45],
        BlockType::Glass => [0.7, 0.85, 0.95],
        BlockType::Water => [0.2, 0.45, 0.85],
        BlockType::Lava => [0.9, 0.35, 0.05],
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

// Genera mesh per un chunk (face culling + luce per faccia).
// world e la posizione del chunk servono per le facce di confine: il voxel
// adiacente puo' vivere nel chunk vicino (fix dei buchi tra chunk).
pub fn mesh_chunk(chunk: &Chunk, world: &World, cx: i32, cz: i32) -> Mesh {
    let cs = CHUNK_SIZE as i32;
    let ox = cx * cs;
    let oz = cz * cs;

    // Voxel in coordinate mondo: (blocco, block light, sky light, livello fluido).
    // Fast path dentro il chunk; world per i voxel di confine.
    let neighbor = |gx: i32, gy: i32, gz: i32| -> (BlockType, u8, bool, u8) {
        if gy < 0 {
            return (BlockType::Stone, 0, false, 0); // sotto il mondo: solido, buio
        }
        if gy >= cs {
            return (BlockType::Air, 0, true, 0); // sopra il mondo: aria illuminata
        }
        let gyu = gy as usize;
        let lx = gx - ox;
        let lz = gz - oz;
        if lx >= 0 && lx < cs && lz >= 0 && lz < cs {
            let (lx, lz) = (lx as usize, lz as usize);
            let b = chunk.get(lx, gyu, lz);
            let bl = chunk.get_light(lx, gyu, lz);
            let sky = is_lit(chunk, lx, gyu, lz);
            let fl = if b.is_fluid() { chunk.get_level(lx, gyu, lz) } else { 0 };
            (b, bl, sky, fl)
        } else {
            let ncx = gx.div_euclid(cs);
            let ncz = gz.div_euclid(cs);
            match world.get(ncx, ncz) {
                Some(c) => {
                    let lx = gx.rem_euclid(cs) as usize;
                    let lz = gz.rem_euclid(cs) as usize;
                    let b = c.get(lx, gyu, lz);
                    let bl = c.get_light(lx, gyu, lz);
                    let sky = is_lit(c, lx, gyu, lz);
                    let fl = if b.is_fluid() { c.get_level(lx, gyu, lz) } else { 0 };
                    (b, bl, sky, fl)
                }
                // Chunk non caricato: tratta come aria (semplifica i confini del mondo)
                None => (BlockType::Air, 0, true, 0),
            }
        }
    };

    // Colore della faccia: base * max(fattore sky, fattore block light).
    // Le torce (self_lit) si illuminano da sole.
    let face_color = |base: [f32; 3], sky: bool, bl: u8, self_lit: bool| -> [f32; 3] {
        if self_lit {
            return base;
        }
        let sky_f = if sky { 1.0 } else { SHADE_DARK };
        let bl_f = if bl == 0 { 0.0 } else { 0.25 + 0.75 * bl as f32 / 15.0 };
        let f = sky_f.max(bl_f);
        [base[0] * f, base[1] * f, base[2] * f]
    };

    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut vertex_count = 0u32;

    // 6 direzioni: +x, -x, +y, -y, +z, -z
    // Per ogni voxel genera le facce esposte (adiacenti non solidi: aria, torcia, vetro)
    for y in 0..CHUNK_SIZE {
        for z in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                let block = chunk.get(x, y, z);
                if block == BlockType::Air {
                    continue;
                }

                // Fluido: altezza proporzionale al livello (sorgente piena,
                // in scorrimento alta level/8) e colore schiuma piu' chiaro
                let fluid = block.is_fluid();
                let level = if fluid { chunk.get_level(x, y, z) } else { 0 };
                let top = if fluid && level < 8 { level as f32 / 8.0 } else { 1.0 };
                let base = {
                    let c = block_color(block);
                    if fluid && level < 8 {
                        [c[0] * 1.15, c[1] * 1.15, c[2] * 1.15]
                    } else {
                        c
                    }
                };
                // Culling: i blocchi non fluidi disegnano la faccia se il
                // vicino non e' solido (invariato). I fluidi invece:
                // - laterali: vicino non solido e non stesso fluido con
                //   livello >= mio (i gradini tra livelli li disegna la cella
                //   piu' alta, una faccia sola per piano);
                // - superiore: non stesso fluido (colonna continua) e non solido;
                // - inferiore: solo verso aria (il fluido sotto disegna gia'
                //   la sua faccia superiore, niente z-fighting ai confini)
                let show_side = |nb: BlockType, nl: u8| -> bool {
                    if fluid {
                        !nb.is_solid() && (nb != block || nl < level)
                    } else {
                        !nb.is_solid()
                    }
                };
                let show_top = |nb: BlockType| -> bool {
                    if fluid {
                        !nb.is_solid() && nb != block
                    } else {
                        !nb.is_solid()
                    }
                };
                let show_bottom = |nb: BlockType| -> bool {
                    if fluid {
                        nb == BlockType::Air
                    } else {
                        !nb.is_solid()
                    }
                };
                let self_lit = block.light_emission() > 0;
                let wx = ox + x as i32;
                let wz = oz + z as i32;
                let yf = y as f32;
                let xf = x as f32;
                let zf = z as f32;

                // +X face (x+1)
                let (nb, nbl, nsky, nl) = neighbor(wx + 1, y as i32, wz);
                if show_side(nb, nl) {
                    let color = face_color(base, nsky, nbl, self_lit);
                    let base_i = vertex_count;
                    vertices.extend_from_slice(&[
                        Vertex { position: [xf + 1.0, yf, zf], color },
                        Vertex { position: [xf + 1.0, yf + top, zf], color },
                        Vertex { position: [xf + 1.0, yf + top, zf + 1.0], color },
                        Vertex { position: [xf + 1.0, yf, zf + 1.0], color },
                    ]);
                    indices.extend_from_slice(&[base_i, base_i + 1, base_i + 2, base_i, base_i + 2, base_i + 3]);
                    vertex_count += 4;
                }

                // -X face (x-1)
                let (nb, nbl, nsky, nl) = neighbor(wx - 1, y as i32, wz);
                if show_side(nb, nl) {
                    let color = face_color(base, nsky, nbl, self_lit);
                    let base_i = vertex_count;
                    vertices.extend_from_slice(&[
                        Vertex { position: [xf, yf, zf], color },
                        Vertex { position: [xf, yf + top, zf], color },
                        Vertex { position: [xf, yf + top, zf + 1.0], color },
                        Vertex { position: [xf, yf, zf + 1.0], color },
                    ]);
                    indices.extend_from_slice(&[base_i, base_i + 2, base_i + 1, base_i, base_i + 3, base_i + 2]);
                    vertex_count += 4;
                }

                // +Y face (y+1): per i fluidi alla meta' dell'altezza del livello
                let (nb, nbl, nsky, _nl) = neighbor(wx, y as i32 + 1, wz);
                if show_top(nb) {
                    let color = face_color(base, nsky, nbl, self_lit);
                    let base_i = vertex_count;
                    vertices.extend_from_slice(&[
                        Vertex { position: [xf, yf + top, zf], color },
                        Vertex { position: [xf, yf + top, zf + 1.0], color },
                        Vertex { position: [xf + 1.0, yf + top, zf + 1.0], color },
                        Vertex { position: [xf + 1.0, yf + top, zf], color },
                    ]);
                    indices.extend_from_slice(&[base_i, base_i + 1, base_i + 2, base_i, base_i + 2, base_i + 3]);
                    vertex_count += 4;
                }

                // -Y face (y-1)
                let (nb, nbl, nsky, _nl) = neighbor(wx, y as i32 - 1, wz);
                if show_bottom(nb) {
                    let color = face_color(base, nsky, nbl, self_lit);
                    let base_i = vertex_count;
                    vertices.extend_from_slice(&[
                        Vertex { position: [xf, yf, zf], color },
                        Vertex { position: [xf + 1.0, yf, zf], color },
                        Vertex { position: [xf + 1.0, yf, zf + 1.0], color },
                        Vertex { position: [xf, yf, zf + 1.0], color },
                    ]);
                    indices.extend_from_slice(&[base_i, base_i + 2, base_i + 1, base_i, base_i + 3, base_i + 2]);
                    vertex_count += 4;
                }

                // +Z face (z+1)
                let (nb, nbl, nsky, nl) = neighbor(wx, y as i32, wz + 1);
                if show_side(nb, nl) {
                    let color = face_color(base, nsky, nbl, self_lit);
                    let base_i = vertex_count;
                    vertices.extend_from_slice(&[
                        Vertex { position: [xf, yf, zf + 1.0], color },
                        Vertex { position: [xf + 1.0, yf, zf + 1.0], color },
                        Vertex { position: [xf + 1.0, yf + top, zf + 1.0], color },
                        Vertex { position: [xf, yf + top, zf + 1.0], color },
                    ]);
                    indices.extend_from_slice(&[base_i, base_i + 1, base_i + 2, base_i, base_i + 2, base_i + 3]);
                    vertex_count += 4;
                }

                // -Z face (z-1)
                let (nb, nbl, nsky, nl) = neighbor(wx, y as i32, wz - 1);
                if show_side(nb, nl) {
                    let color = face_color(base, nsky, nbl, self_lit);
                    let base_i = vertex_count;
                    vertices.extend_from_slice(&[
                        Vertex { position: [xf, yf, zf], color },
                        Vertex { position: [xf + 1.0, yf, zf], color },
                        Vertex { position: [xf + 1.0, yf + top, zf], color },
                        Vertex { position: [xf, yf + top, zf], color },
                    ]);
                    indices.extend_from_slice(&[base_i, base_i + 2, base_i + 1, base_i, base_i + 3, base_i + 2]);
                    vertex_count += 4;
                }
            }
        }
    }

    Mesh { vertices, indices }
}