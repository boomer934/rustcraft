// Chunk voxel storage 16x16x16

pub const CHUNK_SIZE: usize = 16;
pub const CHUNK_AREA: usize = CHUNK_SIZE * CHUNK_SIZE * CHUNK_SIZE;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BlockType {
    Air = 0,
    Stone = 1,
    Grass = 2,
    Dirt = 3,
    Wood = 4,
    Torch = 5,
    Leaves = 6,
    Planks = 7,
    CraftingTable = 8,
    Sand = 9,
    Furnace = 10,
    Glass = 11,
    Water = 12,
    Lava = 13,
}

impl BlockType {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Stone,
            2 => Self::Grass,
            3 => Self::Dirt,
            4 => Self::Wood,
            5 => Self::Torch,
            6 => Self::Leaves,
            7 => Self::Planks,
            8 => Self::CraftingTable,
            9 => Self::Sand,
            10 => Self::Furnace,
            11 => Self::Glass,
            12 => Self::Water,
            13 => Self::Lava,
            _ => Self::Air,
        }
    }

    pub fn as_u8(self) -> u8 {
        self as u8
    }

    // Un blocco opaco blocca la luce; aria, torcia e vetro la attraversano
    pub fn is_opaque(self) -> bool {
        matches!(
            self,
            Self::Stone
                | Self::Grass
                | Self::Dirt
                | Self::Wood
                | Self::Leaves
                | Self::Planks
                | Self::CraftingTable
                | Self::Sand
                | Self::Furnace
        )
    }

    // Un blocco solido blocca la collisione (come above piu' il vetro:
    // la luce lo attraversa ma il player ci sbatte contro)
    pub fn is_solid(self) -> bool {
        self.is_opaque() || self == Self::Glass
    }

    // I fluidi (acqua/lava) non sono ne' opachi ne' solidi: la luce li
    // attraversa, il player ci nuota dentro, il raycast li traverse
    pub fn is_fluid(self) -> bool {
        matches!(self, Self::Water | Self::Lava)
    }

    // Livello di luce emesso dal blocco (0 = none)
    pub fn light_emission(self) -> u8 {
        match self {
            Self::Torch => 14,
            _ => 0,
        }
    }
}

pub struct Chunk {
    pub blocks: Box<[BlockType; CHUNK_AREA]>,
    // Block light per voxel (0 = nessuna luce block, 1..15 = livello)
    pub block_light: Box<[u8; CHUNK_AREA]>,
    // Livello fluido per voxel: 0 = non fluido, 1..7 = in scorrimento,
    // 8 = sorgente. Valido solo dove blocks e' Water/Lava.
    pub levels: Box<[u8; CHUNK_AREA]>,
    pub dirty: bool,
}

impl Chunk {
    pub fn new() -> Self {
        Self {
            blocks: Box::new([BlockType::Air; CHUNK_AREA]),
            block_light: Box::new([0u8; CHUNK_AREA]),
            levels: Box::new([0u8; CHUNK_AREA]),
            dirty: true,
        }
    }

    #[inline]
    pub fn index(x: usize, y: usize, z: usize) -> usize {
        (y * CHUNK_SIZE + z) * CHUNK_SIZE + x
    }

    pub fn get(&self, x: usize, y: usize, z: usize) -> BlockType {
        self.blocks[Self::index(x, y, z)]
    }

    pub fn set(&mut self, x: usize, y: usize, z: usize, block: BlockType) {
        let idx = Self::index(x, y, z);
        self.blocks[idx] = block;
        // Il livello fluido segue il blocco: un fluido piazzato via set()
        // nasce sorgente (8), un blocco non fluido azzera il livello
        self.levels[idx] = if block.is_fluid() { 8 } else { 0 };
        self.dirty = true;
    }

    pub fn get_level(&self, x: usize, y: usize, z: usize) -> u8 {
        self.levels[Self::index(x, y, z)]
    }

    // Piazza un fluido con il suo livello (usato da generazione e flow sim)
    pub fn set_fluid(&mut self, x: usize, y: usize, z: usize, block: BlockType, level: u8) {
        let idx = Self::index(x, y, z);
        self.blocks[idx] = block;
        self.levels[idx] = level;
        self.dirty = true;
    }

    pub fn get_light(&self, x: usize, y: usize, z: usize) -> u8 {
        self.block_light[Self::index(x, y, z)]
    }

    pub fn set_light(&mut self, x: usize, y: usize, z: usize, level: u8) {
        self.block_light[Self::index(x, y, z)] = level;
    }

    pub fn generate_flat(&mut self) {
        // Piano: grass top, dirt below, stone below that
        for x in 0..CHUNK_SIZE {
            for z in 0..CHUNK_SIZE {
                for y in 0..CHUNK_SIZE {
                    let block = if y == 0 {
                        BlockType::Stone
                    } else if y == 1 {
                        BlockType::Dirt
                    } else if y == 2 {
                        BlockType::Grass
                    } else {
                        BlockType::Air
                    };
                    self.set(x, y, z, block);
                }
            }
        }
        self.dirty = false; // freshly generated
    }
}