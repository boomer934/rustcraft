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
}

impl BlockType {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Stone,
            2 => Self::Grass,
            3 => Self::Dirt,
            4 => Self::Wood,
            _ => Self::Air,
        }
    }

    pub fn as_u8(self) -> u8 {
        self as u8
    }
}

pub struct Chunk {
    pub blocks: Box<[BlockType; CHUNK_AREA]>,
    pub dirty: bool,
}

impl Chunk {
    pub fn new() -> Self {
        Self {
            blocks: Box::new([BlockType::Air; CHUNK_AREA]),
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
        self.blocks[Self::index(x, y, z)] = block;
        self.dirty = true;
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