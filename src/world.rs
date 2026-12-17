// World: chunk map + generazione terreno con noise

use crate::chunk::{BlockType, Chunk, CHUNK_SIZE};
use crate::furnace::FurnaceState;
use noise::{NoiseFn, Simplex};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ChunkPos(pub i32, pub i32); // (cx, cz)

// Bioma di una colonna: sceglie i blocchi di superficie (erba o sabbia)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Biome {
    Plains,
    Desert,
}

pub struct World {
    pub chunks: HashMap<ChunkPos, Chunk>,
    // Posizioni mondo di tutte le torce piazzate (per il refresh della luce)
    pub torches: Vec<(i32, i32, i32)>,
    // Stato di ogni furnace piazzata (coordinate mondo): input/fuel/output/progress
    pub furnaces: HashMap<(i32, i32, i32), FurnaceState>,
    simplex: Simplex,
}

impl World {
    pub fn new() -> Self {
        Self {
            chunks: HashMap::new(),
            torches: Vec::new(),
            furnaces: HashMap::new(),
            simplex: Simplex::new(1337),
        }
    }

    // Furnace: registra lo stato di una furnace appena piazzata
    pub fn add_furnace(&mut self, pos: (i32, i32, i32)) {
        self.furnaces.insert(pos, FurnaceState::new());
    }

    // Rimuove lo stato di una furnace (rotta: il contenuto si perde, v1)
    pub fn remove_furnace(&mut self, pos: (i32, i32, i32)) {
        self.furnaces.remove(&pos);
    }

    // Fa avanzare tutte le furnace (anche con la UI chiusa)
    pub fn tick_furnaces(&mut self, dt: f32) {
        for state in self.furnaces.values_mut() {
            state.tick(dt);
        }
    }

    // Voxel solido in coordinate mondo (fuori dai chunk: false)
    pub fn is_solid(&self, x: f32, y: f32, z: f32) -> bool {
        if y < 0.0 {
            return false;
        }
        let cx = (x / CHUNK_SIZE as f32).floor() as i32;
        let cz = (z / CHUNK_SIZE as f32).floor() as i32;
        if let Some(chunk) = self.get(cx, cz) {
            let lx = (x - cx as f32 * CHUNK_SIZE as f32) as usize;
            let ly = y as usize;
            let lz = (z - cz as f32 * CHUNK_SIZE as f32) as usize;
            if lx < CHUNK_SIZE && ly < CHUNK_SIZE && lz < CHUNK_SIZE {
                return chunk.get(lx, ly, lz).is_solid();
            }
        }
        false
    }

    // L'AABB [pos, pos+size] attraversa un blocco solido?
    pub fn is_solid_box(&self, pos: glam::Vec3, size: glam::Vec3) -> bool {
        let max = pos + size;
        let x0 = pos.x.floor() as i32;
        let x1 = (max.x - 0.001).floor() as i32;
        let y0 = pos.y.floor() as i32;
        let y1 = (max.y - 0.001).floor() as i32;
        let z0 = pos.z.floor() as i32;
        let z1 = (max.z - 0.001).floor() as i32;
        for x in x0..=x1 {
            for y in y0..=y1 {
                for z in z0..=z1 {
                    if self.is_solid(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5) {
                        return true;
                    }
                }
            }
        }
        false
    }

    // Altezza del terreno in coordinate mondo (due ottave: collane + dettagli)
    fn terrain_height(&self, wx: i32, wz: i32) -> i32 {
        let h = self.simplex.get([wx as f64 / 64.0, wz as f64 / 64.0]) * 8.0
            + self.simplex.get([wx as f64 / 16.0, wz as f64 / 16.0]) * 3.0;
        (3.0 + h).clamp(1.0, 15.0) as i32
    }

    // Bioma della colonna (wx, wz): noise 2D con offset (decorrelato dall'altura).
    // Deterministico su coordinate mondo.
    fn biome_at(&self, wx: i32, wz: i32) -> Biome {
        let t = self
            .simplex
            .get([wx as f64 / 80.0 + 31.4, wz as f64 / 80.0 + 77.7]);
        if t > 0.25 {
            Biome::Desert
        } else {
            Biome::Plains
        }
    }

    // Caverna: noise 3D con offset. Sopra la soglia il voxel e' aria (camera
    // o bolgia sotterranea). Deterministico su coordinate mondo.
    fn is_cave(&self, wx: i32, wy: i32, wz: i32) -> bool {
        let n = self.simplex.get([
            wx as f64 / 20.0 + 57.1,
            wy as f64 / 20.0 + 12.9,
            wz as f64 / 20.0 + 83.3,
        ]);
        n > 0.45
    }

    // Densita' degli alberi: noise con offset (decorrelato dall'altura del
    // terreno). Ritorna la base del tronco (altezza superficie) se in questa
    // colonna cresce un albero, altrimenti None. Deterministico su coordinate mondo.
    fn tree_root(&self, wx: i32, wz: i32) -> Option<i32> {
        // Nel deserto non crescono alberi
        if self.biome_at(wx, wz) == Biome::Desert {
            return None;
        }
        let d = self
            .simplex
            .get([wx as f64 / 12.0 + 91.7, wz as f64 / 12.0 + 17.3]);
        if d <= 0.5 {
            return None;
        }
        let h = self.terrain_height(wx, wz);
        // Tronco h+1..h+3 e chiome fino a h+5: deve stare in 0..16
        if !(3..=10).contains(&h) {
            return None;
        }
        Some(h)
    }

    // Scrive un albero radicato in coordinate mondo (wx, wz) con base h nel
    // chunk (cx, cz): tronco Wood h+1..h+3, chiome Leaves 5x5 a h+3..h+4 e
    // 3x3 a h+5 (solo dove c'e' aria). Le celle fuori dal chunk sono
    // saltate: cosi' un albero radicato nel chunk vicino scrive anche le sue
    // foglie dentro questo chunk.
    fn grow_tree(&self, chunk: &mut Chunk, cx: i32, cz: i32, wx: i32, wz: i32, h: i32) {
        const CS: i32 = CHUNK_SIZE as i32;
        let lx = wx - cx * CS;
        let lz = wz - cz * CS;
        let inside = |x: i32, y: i32, z: i32| {
            0 <= x && x < CS && 0 <= y && y < CS && 0 <= z && z < CS
        };
        // Tronco: 3 voxel sopra la superficie
        for y in (h + 1)..=(h + 3) {
            if inside(lx, y, lz) {
                chunk.set(lx as usize, y as usize, lz as usize, BlockType::Wood);
            }
        }
        // Chiome: 5x5 a h+3..h+4, 3x3 a h+5
        for y in (h + 3)..=(h + 5) {
            let r = if y == h + 5 { 1 } else { 2 };
            for dx in -r..=r {
                for dz in -r..=r {
                    let (x, z) = (lx + dx, lz + dz);
                    if !inside(x, y, z) {
                        continue;
                    }
                    if chunk.get(x as usize, y as usize, z as usize) == BlockType::Air {
                        chunk.set(x as usize, y as usize, z as usize, BlockType::Leaves);
                    }
                }
            }
        }
    }

    // Genera un chunk collinare: superficie e sottosuolo per bioma (prateria:
    // erba/dirt, deserto: sabbia), stone in profondita; poi le caverne sono
    // scavate con noise 3D sotto la superficie (la superficie resta intatta).
    fn generate_terrain(&self, cx: i32, cz: i32) -> Chunk {
        let mut chunk = Chunk::new();
        for x in 0..CHUNK_SIZE {
            for z in 0..CHUNK_SIZE {
                let wx = cx * CHUNK_SIZE as i32 + x as i32;
                let wz = cz * CHUNK_SIZE as i32 + z as i32;
                let h = self.terrain_height(wx, wz) as usize;
                let desert = self.biome_at(wx, wz) == Biome::Desert;
                for y in 0..CHUNK_SIZE {
                    let block = if y > h {
                        BlockType::Air
                    } else if y == h {
                        if desert {
                            BlockType::Sand
                        } else {
                            BlockType::Grass
                        }
                    } else if y + 3 >= h {
                        if desert {
                            BlockType::Sand
                        } else {
                            BlockType::Dirt
                        }
                    } else {
                        BlockType::Stone
                    };
                    // Caverna: scavo 3D noise nel sottosuolo (1..h); il voxel
                    // di superficie (y == h) e il piano y = 0 restano sempre solidi
                    let block = if y >= 1 && y < h && self.is_cave(wx, y as i32, wz) {
                        BlockType::Air
                    } else {
                        block
                    };
                    chunk.blocks[Chunk::index(x, y, z)] = block;
                }
            }
        }
        // Alberi: scandisce le colonne del chunk con margine 2 (la chiome si
        // estende fino a 2 voxel) cosi' gli alberi radicati nei chunk vicini
        // scrivano anche dentro questo chunk.
        let base_x = cx * CHUNK_SIZE as i32;
        let base_z = cz * CHUNK_SIZE as i32;
        for wx in (base_x - 2)..(base_x + CHUNK_SIZE as i32 + 2) {
            for wz in (base_z - 2)..(base_z + CHUNK_SIZE as i32 + 2) {
                if let Some(h) = self.tree_root(wx, wz) {
                    self.grow_tree(&mut chunk, cx, cz, wx, wz, h);
                }
            }
        }
        chunk.dirty = true; // appena generato: va meshato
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
                if chunk.get(lx, y, lz).is_opaque() {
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

    // Propagazione BFS della block light da una sorgente (coordinate mondo).
    // La luce attraversa i voxel non opachi e scende di 1 per ogni passo.
    pub fn propagate_light(&mut self, sx: i32, sy: i32, sz: i32, level: u8) {
        const CS: i32 = CHUNK_SIZE as i32;
        // La luce vive solo nel layer di chunk y 0..16
        if sy < 0 || sy >= CS {
            return;
        }
        let mut queue: Vec<(i32, i32, i32, u8)> = Vec::new();
        // Sorgente: marca il voxel stesso col livello di emissione
        if let Some(chunk) = self.get_mut(sx.div_euclid(CS), sz.div_euclid(CS)) {
            let lx = sx.rem_euclid(CS) as usize;
            let lz = sz.rem_euclid(CS) as usize;
            if level > chunk.get_light(lx, sy as usize, lz) {
                chunk.set_light(lx, sy as usize, lz, level);
                queue.push((sx, sy, sz, level));
            }
        }
        while let Some((x, y, z, l)) = queue.pop() {
            if l <= 1 {
                continue;
            }
            let nl = l - 1;
            for (dx, dy, dz) in [
                (1, 0, 0), (-1, 0, 0),
                (0, 1, 0), (0, -1, 0),
                (0, 0, 1), (0, 0, -1),
            ] {
                let (nx, ny, nz) = (x + dx, y + dy, z + dz);
                if ny < 0 || ny >= CS {
                    continue;
                }
                let (ncx, ncz) = (nx.div_euclid(CS), nz.div_euclid(CS));
                // Chunk non caricato: la luce non passa (verra' riseminata al caricamento futuro)
                let Some(chunk) = self.get_mut(ncx, ncz) else { continue };
                let lx = nx.rem_euclid(CS) as usize;
                let ly = ny as usize;
                let lz = nz.rem_euclid(CS) as usize;
                // La luce non attraversa blocchi opachi
                if chunk.get(lx, ly, lz).is_opaque() {
                    continue;
                }
                if chunk.get_light(lx, ly, lz) >= nl {
                    continue;
                }
                chunk.set_light(lx, ly, lz, nl);
                queue.push((nx, ny, nz, nl));
            }
        }
    }

    // Piazza una torcia: la aggiungi alla lista e propaga la sua luce
    pub fn place_torch(&mut self, wx: i32, wy: i32, wz: i32) {
        self.torches.push((wx, wy, wz));
        self.propagate_light(wx, wy, wz, 14);
    }

    // C'e' una torcia entro 28 voxel da (px,py,pz)? (15 raggio clear + 13 portata luce)
    fn torch_near(&self, px: i32, py: i32, pz: i32) -> bool {
        self.torches.iter().any(|&(tx, ty, tz)| {
            (tx - px).abs() <= 28 && (ty - py).abs() <= 28 && (tz - pz).abs() <= 28
        })
    }

    // Azzera il block light in un cube +-15 attorno a (px,py,pz), y dentro 0..16
    fn clear_light_around(&mut self, px: i32, py: i32, pz: i32) {
        const CS: i32 = CHUNK_SIZE as i32;
        let y0 = (py - 15).max(0);
        let y1 = (py + 15).min(CS - 1);
        for x in px - 15..=px + 15 {
            for z in pz - 15..=pz + 15 {
                let (cx, cz) = (x.div_euclid(CS), z.div_euclid(CS));
                let Some(chunk) = self.get_mut(cx, cz) else { continue };
                let lx = x.rem_euclid(CS) as usize;
                let lz = z.rem_euclid(CS) as usize;
                for y in y0..=y1 {
                    chunk.set_light(lx, y as usize, lz, 0);
                }
            }
        }
    }

    // Risemina la luce di tutte le torce entro 28 da (px,py,pz)
    fn reseed_torches_around(&mut self, px: i32, py: i32, pz: i32) {
        let seeds: Vec<(i32, i32, i32)> = self
            .torches
            .iter()
            .copied()
            .filter(|&(tx, ty, tz)| {
                (tx - px).abs() <= 28 && (ty - py).abs() <= 28 && (tz - pz).abs() <= 28
            })
            .collect();
        for (tx, ty, tz) in seeds {
            self.propagate_light(tx, ty, tz, 14);
        }
    }

    // Rimozione torcia: togila dalla lista, azzera la sua luce e risemina le altre vicine
    pub fn remove_torch(&mut self, wx: i32, wy: i32, wz: i32) {
        self.torches.retain(|t| *t != (wx, wy, wz));
        self.clear_light_around(wx, wy, wz);
        self.reseed_torches_around(wx, wy, wz);
    }

    // Dopo ogni modifica al mondo (blocco piazzato o rotto): se una torcia
    // vicina influisce sulla luce della zona, azzera il block light in un
    // cube +-15 attorno alla modifica e risemina le torce entro 28.
    pub fn refresh_light(&mut self, px: i32, py: i32, pz: i32) {
        if self.torches.is_empty() || !self.torch_near(px, py, pz) {
            return;
        }
        self.clear_light_around(px, py, pz);
        self.reseed_torches_around(px, py, pz);
    }

    // Genera chunks in un radius attorno a (px, pz) in coordinate mondo.
    // I chunk nuovi nascono con block light azzerata: se ne' stato generato
    // qualcuno, riseminiamo tutta la luce (reseed_all_torches) perche' la
    // luce delle torce vicine attraversi il confine verso i chunk nuovi.
    pub fn ensure_loaded(&mut self, px: f32, pz: f32, radius: i32) {
        let cx = (px / CHUNK_SIZE as f32).floor() as i32;
        let cz = (pz / CHUNK_SIZE as f32).floor() as i32;

        let mut generated = false;
        for dx in -radius..=radius {
            for dz in -radius..=radius {
                let pos = ChunkPos(cx + dx, cz + dz);
                if !self.chunks.contains_key(&pos) {
                    let chunk = self.generate_terrain(cx + dx, cz + dz);
                    self.chunks.insert(pos, chunk);
                    generated = true;
                }
            }
        }
        if generated {
            self.reseed_all_torches();
        }
    }

    // Risemina la block light: azzera i chunk caricati e ri-propaga ogni
    // torcia. La luce di un voxel e' il max dei contributi delle torce, e
    // la ri-propagazione partendo da zero e' l'unico modo corretto di
    // ripristinare la luce oltre i confini dei chunk appena generati (una
    // ri-propagazione incrementale salterbbe le celle gia' illuminate e
    // non raggiungerebbe i voxel piu' scuri del chunk nuovo).
    pub fn reseed_all_torches(&mut self) {
        for chunk in self.chunks.values_mut() {
            for l in chunk.block_light.iter_mut() {
                *l = 0;
            }
        }
        let torches: Vec<(i32, i32, i32)> = self.torches.clone();
        for (tx, ty, tz) in torches {
            self.propagate_light(tx, ty, tz, 14);
        }
    }

    // Marca dirty una regione di chunk (Chebyshev in chunk) attorno a (wx, wz).
    // Dopo una modifica al mondo: il chunk modificato, i vicini (facce ai
    // confini) e la regione della block light (raggio 15 voxel = al piu' 1
    // chunk di distanza).
    pub fn mark_dirty_around(&mut self, wx: i32, wz: i32, radius: i32) {
        const CS: i32 = CHUNK_SIZE as i32;
        let cx = wx.div_euclid(CS);
        let cz = wz.div_euclid(CS);
        for dx in -radius..=radius {
            for dz in -radius..=radius {
                if let Some(chunk) = self.get_mut(cx + dx, cz + dz) {
                    chunk.dirty = true;
                }
            }
        }
    }

    // Scarica i chunk oltre il raggio (Chebyshev) dal chunk di (px, pz).
    // Ritorna le posizioni rimosse per liberare i buffer GPU. La luce delle
    // torce viene riseminata al ricaricamento (ensure_loaded).
    pub fn unload_far(&mut self, px: f32, pz: f32, keep_radius: i32) -> Vec<ChunkPos> {
        const CS: i32 = CHUNK_SIZE as i32;
        let cx = (px / CHUNK_SIZE as f32).floor() as i32;
        let cz = (pz / CHUNK_SIZE as f32).floor() as i32;
        let mut removed = Vec::new();
        self.chunks.retain(|pos, _| {
            let far = (pos.0 - cx).abs() > keep_radius || (pos.1 - cz).abs() > keep_radius;
            if far {
                removed.push(*pos);
            }
            !far
        });
        removed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Due chunk vuoti adiacenti lungo x: (0,0) e (1,0)
    fn world_with_chunks() -> World {
        let mut w = World::new();
        w.chunks.insert(ChunkPos(0, 0), Chunk::new());
        w.chunks.insert(ChunkPos(1, 0), Chunk::new());
        w
    }

    #[test]
    fn torch_light_propagates_and_attenuates() {
        let mut w = world_with_chunks();
        w.place_torch(4, 5, 4);
        let c0 = w.get(0, 0).unwrap();
        let c1 = w.get(1, 0).unwrap();
        assert_eq!(c0.get_light(4, 5, 4), 14); // sorgente
        assert_eq!(c0.get_light(5, 5, 4), 13);
        assert_eq!(c0.get_light(6, 5, 4), 12);
        // Attraversa il confine: x mondo 16 = locale 0 del chunk (1,0)
        assert_eq!(c1.get_light(0, 5, 4), 2);
        assert_eq!(c1.get_light(1, 5, 4), 1);
        assert_eq!(c1.get_light(2, 5, 4), 0); // 14 - 14 passi = 0, non propagata
    }

    #[test]
    fn opaque_blocks_light() {
        let mut w = world_with_chunks();
        w.get_mut(0, 0).unwrap().set(5, 5, 4, BlockType::Stone);
        w.place_torch(4, 5, 4);
        let c0 = w.get(0, 0).unwrap();
        assert_eq!(c0.get_light(4, 5, 4), 14); // sorgente
        assert_eq!(c0.get_light(5, 5, 4), 0); // il stone blocca: mai illuminato
        assert_eq!(c0.get_light(3, 5, 4), 13); // l'altro lato continua a funzionare
    }

    #[test]
    fn remove_torch_clears_and_reseeds() {
        let mut w = world_with_chunks();
        w.place_torch(4, 5, 4);
        w.place_torch(20, 5, 4); // seconda torcia: deve essere riseminata dopo la rimozione
        w.remove_torch(4, 5, 4);
        let c0 = w.get(0, 0).unwrap();
        let c1 = w.get(1, 0).unwrap();
        assert_eq!(c0.get_light(4, 5, 4), 0); // luce della torcia rimossa cancellata
        assert_eq!(c0.get_light(6, 5, 4), 0);
        assert_eq!(c1.get_light(0, 5, 4), 0);
        assert_eq!(c1.get_light(4, 5, 4), 14); // torcia vicina (world 20) riseminata
        assert_eq!(w.torches, vec![(20, 5, 4)]);
    }

    #[test]
    fn generated_chunks_are_dirty() {
        let mut w = World::new();
        w.ensure_loaded(0.0, 0.0, 1);
        // 3x3 chunk generati: tutti da meshare
        assert!(w.chunks.values().all(|c| c.dirty));
    }

    #[test]
    fn mark_dirty_around_sets_chunk_region() {
        let mut w = World::new();
        w.ensure_loaded(0.0, 0.0, 1);
        for c in w.chunks.values_mut() {
            c.dirty = false;
        }
        w.mark_dirty_around(8, 8, 1);
        // regione 3x3 attorno al chunk (0,0): tutti dirty
        assert!(w.chunks.values().all(|c| c.dirty));
        // radius 0: solo il chunk centrale
        for c in w.chunks.values_mut() {
            c.dirty = false;
        }
        w.mark_dirty_around(20, 20, 0); // chunk (1,1)
        assert!(w.get(1, 1).unwrap().dirty);
        assert!(!w.get(0, 0).unwrap().dirty);
        assert!(!w.get(1, 0).unwrap().dirty);
    }

    #[test]
    fn unload_far_removes_distant_chunks() {
        let mut w = World::new();
        w.ensure_loaded(0.0, 0.0, 2); // 5x5 = 25 chunk
        assert_eq!(w.chunks.len(), 25);
        // player vicino: tutto entro il raggio di 4
        assert!(w.unload_far(8.0, 8.0, 4).is_empty());
        // player lontano (chunk 4,4): tiene solo il chunk a Chebyshev <= 2
        let removed = w.unload_far(64.0, 64.0, 2);
        assert_eq!(removed.len(), 24);
        assert_eq!(w.chunks.len(), 1);
        assert!(w.get(2, 2).is_some());
    }

    #[test]
    fn reseed_restores_cross_chunk_torch_light() {
        let mut w = world_with_chunks(); // chunk vuoti (0,0) e (1,0)
        w.place_torch(4, 5, 4);
        assert_eq!(w.get(1, 0).unwrap().get_light(0, 5, 4), 2); // luce oltre il confine
        // Simula unload/reload del chunk (1,0): luce azzerata come chunk nuovo
        w.chunks.insert(ChunkPos(1, 0), Chunk::new());
        assert_eq!(w.get(1, 0).unwrap().get_light(0, 5, 4), 0);
        // Il reseed alla generazione ripristina la luce attraversata dal confine
        w.reseed_all_torches();
        assert_eq!(w.get(1, 0).unwrap().get_light(0, 5, 4), 2);
        assert_eq!(w.get(0, 0).unwrap().get_light(5, 5, 4), 13);
    }

    // Primo tronco trovato scansionando i chunk: (chunk, x, y base, z)
    fn first_trunk(w: &World) -> Option<(ChunkPos, usize, usize, usize)> {
        for (pos, c) in &w.chunks {
            for x in 0..CHUNK_SIZE {
                for z in 0..CHUNK_SIZE {
                    for y in 0..CHUNK_SIZE {
                        if c.get(x, y, z) == BlockType::Wood {
                            return Some((*pos, x, y, z));
                        }
                    }
                }
            }
        }
        None
    }

    #[test]
    fn trees_generate_in_world() {
        let mut w = World::new();
        w.ensure_loaded(0.0, 0.0, 1); // 3x3 chunk
        let wood: usize = w
            .chunks
            .values()
            .flat_map(|c| c.blocks.iter())
            .filter(|b| **b == BlockType::Wood)
            .count();
        assert!(wood > 0, "nessun albero generato: densita' troppo bassa");
        // Sanity: non puo' essere troppo fittamente popolato
        assert!(wood < 20000, "troppi blocchi legno: densita' troppo alta");
    }

    #[test]
    fn tree_shape_trunk_and_canopy() {
        let mut w = World::new();
        w.ensure_loaded(0.0, 0.0, 1);
        let (pos, x, base, z) = first_trunk(&w).expect("nessun albero generato");
        let c = w.get(pos.0, pos.1).unwrap();
        // Superficie sotto il tronco: erba
        assert_eq!(c.get(x, base - 1, z), BlockType::Grass);
        // Tronco: 3 voxel Wood
        assert_eq!(c.get(x, base, z), BlockType::Wood);
        assert_eq!(c.get(x, base + 1, z), BlockType::Wood);
        assert_eq!(c.get(x, base + 2, z), BlockType::Wood);
        // Chiome: 5x5 a base+2..base+3 (il centro a base+3 era aria -> Leaves),
        // 3x3 a base+4 (centro Leaves)
        assert_eq!(c.get(x, base + 3, z), BlockType::Leaves);
        assert_eq!(c.get(x, base + 4, z), BlockType::Leaves);
        if x >= 2 && z >= 2 {
            // angolo del 5x5 a base+3
            assert_eq!(c.get(x - 2, base + 3, z - 2), BlockType::Leaves);
        }
    }

    #[test]
    fn tree_generation_is_chunk_local_and_deterministic() {
        // Il chunk (1,0) deve uscire identico sia generato da solo sia
        // generato insieme al vicino: gli alberi che attraversano il confine
        // sono completi grazie al margine 2 nella scansione delle colonne.
        let alone = World::new().generate_terrain(1, 0);
        let mut w = World::new();
        w.get_or_generate(0, 0);
        w.get_or_generate(1, 0);
        let together = w.get(1, 0).unwrap();
        assert_eq!(alone.blocks[..], together.blocks[..]);
        // Determinismo: stessa generazione due volte
        let again = World::new().generate_terrain(1, 0);
        assert_eq!(alone.blocks[..], again.blocks[..]);
    }

    #[test]
    fn desert_biome_generates_sand() {
        let mut w = World::new();
        w.ensure_loaded(0.0, 0.0, 3); // 7x7 = 49 chunk
        let sand: usize = w
            .chunks
            .values()
            .flat_map(|c| c.blocks.iter())
            .filter(|b| **b == BlockType::Sand)
            .count();
        assert!(sand > 0, "nessun deserto generato");
        // In una colonna desertica la superficie e' sabbia (mai erba)
        let mut checked = 0;
        for (pos, c) in &w.chunks {
            for x in 0..CHUNK_SIZE {
                for z in 0..CHUNK_SIZE {
                    let wx = pos.0 * CHUNK_SIZE as i32 + x as i32;
                    let wz = pos.1 * CHUNK_SIZE as i32 + z as i32;
                    if w.biome_at(wx, wz) == Biome::Desert {
                        let h = w.terrain_height(wx, wz);
                        assert_eq!(c.get(x, h as usize, z), BlockType::Sand);
                        checked += 1;
                    }
                }
            }
        }
        assert!(checked > 0);
        eprintln!("colonne desertiche: {checked}, blocchi sabbia: {sand}");
    }

    #[test]
    fn caves_carve_underground_but_keep_surface() {
        let mut w = World::new();
        w.ensure_loaded(0.0, 0.0, 2); // 5x5 chunk
        let mut underground_air = 0usize;
        let mut underground_total = 0usize;
        for (pos, c) in &w.chunks {
            for x in 0..CHUNK_SIZE {
                for z in 0..CHUNK_SIZE {
                    let wx = pos.0 * CHUNK_SIZE as i32 + x as i32;
                    let wz = pos.1 * CHUNK_SIZE as i32 + z as i32;
                    let h = w.terrain_height(wx, wz);
                    // La superficie non viene mai scavata (spawn sicuro)
                    assert_ne!(c.get(x, h as usize, z), BlockType::Air);
                    for y in 1..h {
                        underground_total += 1;
                        if c.get(x, y as usize, z) == BlockType::Air {
                            underground_air += 1;
                        }
                    }
                }
            }
        }
        let frac = underground_air as f64 / underground_total as f64;
        assert!(underground_air > 0, "nessuna caverna scavata");
        assert!(frac < 0.30, "caverne troppo dense: {:.3}", frac);
        eprintln!("aria sottosuolo: {}/{} ({:.1}%)", underground_air, underground_total, frac * 100.0);
    }

    #[test]
    fn caves_and_biomes_are_deterministic() {
        let a = World::new().generate_terrain(2, 3);
        let b = World::new().generate_terrain(2, 3);
        assert_eq!(a.blocks[..], b.blocks[..]);
    }
}