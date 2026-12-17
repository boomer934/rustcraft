// World: chunk map + generazione terreno con noise

use crate::chunk::{BlockType, Chunk, CHUNK_SIZE};
use crate::furnace::FurnaceState;
use noise::{NoiseFn, Simplex};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ChunkPos(pub i32, pub i32); // (cx, cz)

// Livello del mare (sottoterra): l'aria delle caverne a y <= SEA_LEVEL si
// inonda con acqua sorgente; y 1..2 delle caverne diventa lava.
pub const SEA_LEVEL: i32 = 5;
// Secondi tra un passo della flow sim e catch-up massimo (dopo una pausa
// lunga il backlog viene scartato, niente spiral di step)
const FLUID_STEP: f32 = 0.25;
const FLUID_MAX_STEPS: u32 = 4;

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
    // Accumulatore del tick fluidi (un passo della flow sim ogni FLUID_STEP s)
    fluid_accum: f32,
    simplex: Simplex,
}

impl World {
    pub fn new() -> Self {
        Self {
            chunks: HashMap::new(),
            torches: Vec::new(),
            furnaces: HashMap::new(),
            fluid_accum: 0.0,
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

    // Cellina fluido in coordinate mondo: (blocco, livello). None se y fuori
    // dal layer o chunk non caricato.
    fn cell_at(&self, x: i32, y: i32, z: i32) -> Option<(BlockType, u8)> {
        if y < 0 || y >= CHUNK_SIZE as i32 {
            return None;
        }
        let cs = CHUNK_SIZE as i32;
        let chunk = self.get(x.div_euclid(cs), z.div_euclid(cs))?;
        let lx = x.rem_euclid(cs) as usize;
        let lz = z.rem_euclid(cs) as usize;
        Some((chunk.get(lx, y as usize, lz), chunk.get_level(lx, y as usize, lz)))
    }

    // Piazza un fluido in coordinate mondo (marca il chunk dirty)
    fn set_cell_fluid(&mut self, x: i32, y: i32, z: i32, block: BlockType, level: u8) {
        let cs = CHUNK_SIZE as i32;
        if let Some(chunk) = self.get_mut(x.div_euclid(cs), z.div_euclid(cs)) {
            let lx = x.rem_euclid(cs) as usize;
            let lz = z.rem_euclid(cs) as usize;
            chunk.set_fluid(lx, y as usize, lz, block, level);
        }
    }

    // Blocco fluido in coordinate f32 (per il nuoto): None se non fluido
    pub fn fluid_at(&self, x: f32, y: f32, z: f32) -> Option<BlockType> {
        if y < 0.0 || y >= CHUNK_SIZE as f32 {
            return None;
        }
        let cx = (x / CHUNK_SIZE as f32).floor() as i32;
        let cz = (z / CHUNK_SIZE as f32).floor() as i32;
        if let Some(chunk) = self.get(cx, cz) {
            let lx = (x - cx as f32 * CHUNK_SIZE as f32) as usize;
            let ly = y as usize;
            let lz = (z - cz as f32 * CHUNK_SIZE as f32) as usize;
            if lx < CHUNK_SIZE && ly < CHUNK_SIZE && lz < CHUNK_SIZE {
                let b = chunk.get(lx, ly, lz);
                if b.is_fluid() {
                    return Some(b);
                }
            }
        }
        None
    }

    // Fa avanzare la flow sim dei fluidi: un passo ogni FLUID_STEP secondi
    pub fn tick_fluids(&mut self, dt: f32) {
        self.fluid_accum += dt;
        let mut steps = 0;
        while self.fluid_accum >= FLUID_STEP && steps < FLUID_MAX_STEPS {
            self.fluid_step();
            self.fluid_accum -= FLUID_STEP;
            steps += 1;
        }
        if steps == FLUID_MAX_STEPS {
            self.fluid_accum = 0.0; // backlog scartato dopo una pausa lunga
        }
    }

    // Un passo della flow sim: caduta (il fluido sotto scende stesso livello),
    // dispersione orizzontale (livello > 1, vicino aria con supporto solido
    // sotto -> livello - 1) e asciugatura (livello < 8 senza vicino della
    // stessa fluido con livello maggiore -> rimosso; la cellina sopra della
    // stessa fluido sostiene la catena di caduta). Due passate: prima si
    // calcolano tutte le aggiunte in sola lettura e si applicano, poi si
    // calcola e applica l'asciugatura.
    fn fluid_step(&mut self) {
        const CS: i32 = CHUNK_SIZE as i32;
        // Passata 1: aggiunte (caduta + dispersione)
        let mut adds: Vec<(i32, i32, i32, BlockType, u8)> = Vec::new();
        for (&pos, chunk) in &self.chunks {
            let ox = pos.0 * CS;
            let oz = pos.1 * CS;
            for y in 0..CHUNK_SIZE {
                for z in 0..CHUNK_SIZE {
                    for x in 0..CHUNK_SIZE {
                        let idx = Chunk::index(x, y, z);
                        let block = chunk.blocks[idx];
                        let level = chunk.levels[idx];
                        if level == 0 {
                            continue;
                        }
                        let (wx, wz, yi) = (ox + x as i32, oz + z as i32, y as i32);
                        // Caduta: sotto aria -> stesso fluido, stesso livello
                        if yi > 0 && self.cell_at(wx, yi - 1, wz) == Some((BlockType::Air, 0)) {
                            adds.push((wx, yi - 1, wz, block, level));
                        }
                        // Dispersione orizzontale
                        if level > 1 {
                            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                                let (nx, nz) = (wx + dx, wz + dz);
                                if self.cell_at(nx, yi, nz) != Some((BlockType::Air, 0)) {
                                    continue;
                                }
                                // Supporto: solido sotto il vicino (sotto il
                                // mondo y = 0 conta solido)
                                let supported = yi == 0
                                    || self
                                        .cell_at(nx, yi - 1, nz)
                                        .is_some_and(|(b, _)| b.is_solid());
                                if supported {
                                    adds.push((nx, yi, nz, block, level - 1));
                                }
                            }
                        }
                    }
                }
            }
        }
        // Applica le aggiunte: aria -> piazza; stesso fluido con livello
        // minore -> alza; altro fluido -> salta (acqua e lava non si mischiano)
        for (x, y, z, block, level) in adds {
            match self.cell_at(x, y, z) {
                Some((BlockType::Air, _)) => self.set_cell_fluid(x, y, z, block, level),
                Some((b, l)) if b == block && l < level => {
                    self.set_cell_fluid(x, y, z, block, level)
                }
                _ => {}
            }
        }
        // Passata 2: asciugatura
        let mut dries: Vec<(i32, i32, i32)> = Vec::new();
        for (&pos, chunk) in &self.chunks {
            let ox = pos.0 * CS;
            let oz = pos.1 * CS;
            for y in 0..CHUNK_SIZE {
                for z in 0..CHUNK_SIZE {
                    for x in 0..CHUNK_SIZE {
                        let idx = Chunk::index(x, y, z);
                        let block = chunk.blocks[idx];
                        let level = chunk.levels[idx];
                        if level == 0 || level == 8 || !block.is_fluid() {
                            continue;
                        }
                        let (wx, wz, yi) = (ox + x as i32, oz + z as i32, y as i32);
                        let mut supported = false;
                        for (dx, dy, dz) in [
                            (1, 0, 0), (-1, 0, 0),
                            (0, 0, 1), (0, 0, -1),
                            (0, -1, 0), (0, 1, 0),
                        ] {
                            let (nx, ny, nz) = (wx + dx, yi + dy, wz + dz);
                            let Some((nb, nl)) = self.cell_at(nx, ny, nz) else {
                                continue;
                            };
                            if nb != block {
                                continue;
                            }
                            // La cellina sopra (stesso fluido, qualsiasi
                            // livello) sostiene la catena di caduta; le
                            // altre direzioni servono un livello maggiore
                            if dy == 1 || nl > level {
                                supported = true;
                                break;
                            }
                        }
                        if !supported {
                            dries.push((wx, yi, wz));
                        }
                    }
                }
            }
        }
        for (x, y, z) in dries {
            // Tra la scansione e l'applicazione non ci sono scritture: la
            // cellina e' ancora lo stesso fluido
            self.set_cell_fluid(x, y, z, BlockType::Air, 0);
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
        // Inondazione: l'aria delle caverne a y <= SEA_LEVEL diventa acqua
        // sorgente, y 1..2 lava. L'aria di superficie (y > h) non si inonda.
        for x in 0..CHUNK_SIZE {
            for z in 0..CHUNK_SIZE {
                let wx = cx * CHUNK_SIZE as i32 + x as i32;
                let wz = cz * CHUNK_SIZE as i32 + z as i32;
                let h = self.terrain_height(wx, wz);
                for y in 1..h {
                    if chunk.blocks[Chunk::index(x, y as usize, z)] == BlockType::Air {
                        if y <= 2 {
                            chunk.set_fluid(x, y as usize, z, BlockType::Lava, 8);
                        } else if y <= SEA_LEVEL {
                            chunk.set_fluid(x, y as usize, z, BlockType::Water, 8);
                        }
                    }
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
        assert_eq!(a.levels[..], b.levels[..]);
    }

    // Pavimento di stone a y=3 in tutto il chunk (0,0): i fluidi a y=4 non cadono
    fn world_with_floor() -> World {
        let mut w = world_with_chunks();
        let c = w.get_mut(0, 0).unwrap();
        for x in 0..CHUNK_SIZE {
            for z in 0..CHUNK_SIZE {
                c.set(x, 3, z, BlockType::Stone);
            }
        }
        w
    }

    #[test]
    fn fluid_falls_keeping_level() {
        let mut w = world_with_chunks();
        w.get_mut(0, 0).unwrap().set_fluid(4, 8, 4, BlockType::Water, 8);
        for _ in 0..3 {
            w.fluid_step();
        }
        let c = w.get(0, 0).unwrap();
        // La colonna scende di 3 mantenendo il livello sorgente
        for y in 5..=8 {
            assert_eq!(c.get(4, y, 4), BlockType::Water, "y={y}");
            assert_eq!(c.get_level(4, y, 4), 8, "y={y}");
        }
        assert_eq!(c.get(4, 4, 4), BlockType::Air);
    }

    #[test]
    fn fluid_spreads_with_level_decay() {
        let mut w = world_with_floor();
        w.get_mut(0, 0).unwrap().set_fluid(4, 4, 4, BlockType::Water, 8);
        for _ in 0..7 {
            w.fluid_step();
        }
        let c = w.get(0, 0).unwrap();
        assert_eq!(c.get(4, 4, 4), BlockType::Water);
        assert_eq!(c.get_level(4, 4, 4), 8); // la sorgente non si asciuga
        assert_eq!(c.get_level(5, 4, 4), 7); // distanza 1
        assert_eq!(c.get_level(11, 4, 4), 1); // distanza 7: il livello e' 8 - d
        assert_eq!(c.get(12, 4, 4), BlockType::Air); // distanza 8: non raggiunta
        assert_eq!(c.get_level(4, 4, 11), 1);
        assert_eq!(c.get(4, 4, 12), BlockType::Air);
        // In -x/-z la dispersione si ferma al confine del chunk (cell_at None)
        assert_eq!(c.get_level(0, 4, 4), 4);
        assert_eq!(c.get_level(4, 4, 0), 4);
    }

    #[test]
    fn fluid_dries_when_unsupported() {
        let mut w = world_with_chunks();
        let c = w.get_mut(0, 0).unwrap();
        c.set(7, 3, 4, BlockType::Stone); // supporto sotto il vicino
        c.set_fluid(8, 4, 4, BlockType::Water, 8);
        w.fluid_step();
        assert_eq!(w.get(0, 0).unwrap().get_level(7, 4, 4), 7);
        // Tagliamo la sorgente: il livello 7 senza vicini non si asciuga subito,
        // ma al passo successivo se' orfano e decade ad aria
        w.get_mut(0, 0).unwrap().set(8, 4, 4, BlockType::Air);
        w.fluid_step();
        assert_eq!(w.get(0, 0).unwrap().get(7, 4, 4), BlockType::Air);
    }

    #[test]
    fn fluid_cell_above_supports_falling_chain() {
        let mut w = world_with_chunks();
        let c = w.get_mut(0, 0).unwrap();
        c.set(4, 3, 4, BlockType::Stone); // appoggio: la cellina non cade
        c.set_fluid(4, 4, 4, BlockType::Water, 3);
        c.set_fluid(4, 5, 4, BlockType::Water, 3);
        w.fluid_step();
        let c = w.get(0, 0).unwrap();
        // La cellina sotto e' sostenuta da quella sopra (stesso fluido,
        // qualsiasi livello); quella sopra e' orfana e si asciuga
        assert_eq!(c.get(4, 4, 4), BlockType::Water);
        assert_eq!(c.get_level(4, 4, 4), 3);
        assert_eq!(c.get(4, 5, 4), BlockType::Air);
    }

    #[test]
    fn water_and_lava_do_not_mix() {
        let mut w = world_with_chunks();
        let c = w.get_mut(0, 0).unwrap();
        c.set(4, 3, 4, BlockType::Stone);
        c.set(5, 3, 4, BlockType::Stone);
        c.set_fluid(4, 4, 4, BlockType::Water, 8);
        c.set_fluid(5, 4, 4, BlockType::Lava, 8);
        w.fluid_step();
        let c = w.get(0, 0).unwrap();
        // L'acqua non puo' occupare la cella della lava e viceversa
        assert_eq!(c.get(5, 4, 4), BlockType::Lava);
        assert_eq!(c.get_level(5, 4, 4), 8);
        assert_eq!(c.get(4, 4, 4), BlockType::Water);
    }

    #[test]
    fn generation_floods_cave_air_below_sea_level() {
        let mut w = World::new();
        w.ensure_loaded(0.0, 0.0, 2); // 5x5 chunk
        let mut water = 0usize;
        let mut lava = 0usize;
        for (pos, c) in &w.chunks {
            for x in 0..CHUNK_SIZE {
                for z in 0..CHUNK_SIZE {
                    let wx = pos.0 * CHUNK_SIZE as i32 + x as i32;
                    let wz = pos.1 * CHUNK_SIZE as i32 + z as i32;
                    let h = w.terrain_height(wx, wz);
                    for y in 0..CHUNK_SIZE {
                        let y = y as i32;
                        let b = c.get(x, y as usize, z);
                        if !b.is_fluid() {
                            continue;
                        }
                        // I fluidi generati sono sempre sorgenti e mai in superficie
                        assert_eq!(c.get_level(x, y as usize, z), 8);
                        assert!(y < h, "fluido a y={y} sopra la superficie h={h}");
                        match b {
                            BlockType::Lava => {
                                assert!(y <= 2, "lava a y={y}");
                                lava += 1;
                            }
                            BlockType::Water => {
                                assert!((3..=SEA_LEVEL).contains(&y), "acqua a y={y}");
                                water += 1;
                            }
                            _ => unreachable!(),
                        }
                    }
                }
            }
        }
        assert!(water + lava > 0, "nessuna caverna allagata");
    }
}