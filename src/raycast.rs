// Raycast voxel: algoritmo DDA (Amanides & Kennedy)

use crate::chunk::{BlockType, CHUNK_SIZE};
use crate::world::World;
use glam::Vec3;

pub struct RaycastHit {
    pub chunk_pos: (i32, i32),       // (cx, cz)
    pub local: (usize, usize, usize), // (x, y, z) nel chunk
    pub world_pos: (i32, i32, i32),   // coordinate mondo del blocco colpito
    pub normal: Vec3,                 // normale della faccia d'ingresso
    pub dist: f32,                    // distanza del hit dal ray origin
}

pub fn raycast_voxel(
    world: &World,
    origin: Vec3,
    direction: Vec3,
    max_dist: f32,
) -> Option<RaycastHit> {
    let dir = direction.normalize();

    // Voxel iniziale
    let mut px = origin.x.floor() as i32;
    let mut py = origin.y.floor() as i32;
    let mut pz = origin.z.floor() as i32;

    // Direzione del passo per asse
    let step_x = if dir.x >= 0.0 { 1 } else { -1 };
    let step_y = if dir.y >= 0.0 { 1 } else { -1 };
    let step_z = if dir.z >= 0.0 { 1 } else { -1 };

    // tMax: distanza fino al primo confine di voxel per asse
    let mut t_max_x = if dir.x != 0.0 {
        if dir.x > 0.0 {
            (px + 1) as f32 - origin.x
        } else {
            origin.x - px as f32
        }
    } else {
        f32::INFINITY
    } / dir.x.abs();

    let mut t_max_y = if dir.y != 0.0 {
        if dir.y > 0.0 {
            (py + 1) as f32 - origin.y
        } else {
            origin.y - py as f32
        }
    } else {
        f32::INFINITY
    } / dir.y.abs();

    let mut t_max_z = if dir.z != 0.0 {
        if dir.z > 0.0 {
            (pz + 1) as f32 - origin.z
        } else {
            origin.z - pz as f32
        }
    } else {
        f32::INFINITY
    } / dir.z.abs();

    // tDelta: distanza fra due confini consecutivi per asse
    let t_delta_x = if dir.x != 0.0 {
        1.0 / dir.x.abs()
    } else {
        f32::INFINITY
    };
    let t_delta_y = if dir.y != 0.0 {
        1.0 / dir.y.abs()
    } else {
        f32::INFINITY
    };
    let t_delta_z = if dir.z != 0.0 {
        1.0 / dir.z.abs()
    } else {
        f32::INFINITY
    };

    let mut t = 0.0f32;
    let mut normal = Vec3::ZERO;

    while t <= max_dist {
        // Controlla il voxel corrente
        if let Some(hit) = check_voxel(world, px, py, pz, normal, t) {
            return Some(hit);
        }

        // Avanza al voxel successivo (asse con tMax minore)
        if t_max_x <= t_max_y && t_max_x <= t_max_z {
            px += step_x;
            t = t_max_x;
            t_max_x += t_delta_x;
            normal = Vec3::new(-step_x as f32, 0.0, 0.0);
        } else if t_max_y <= t_max_z {
            py += step_y;
            t = t_max_y;
            t_max_y += t_delta_y;
            normal = Vec3::new(0.0, -step_y as f32, 0.0);
        } else {
            pz += step_z;
            t = t_max_z;
            t_max_z += t_delta_z;
            normal = Vec3::new(0.0, 0.0, -step_z as f32);
        }
    }

    None
}

fn check_voxel(world: &World, wx: i32, wy: i32, wz: i32, normal: Vec3, dist: f32) -> Option<RaycastHit> {
    if wy < 0 || wy >= CHUNK_SIZE as i32 {
        return None;
    }

    // Coordinate chunk (floor division per supportare koordinative negative)
    let cx = wx.div_euclid(CHUNK_SIZE as i32);
    let cz = wz.div_euclid(CHUNK_SIZE as i32);
    let lx = wx.rem_euclid(CHUNK_SIZE as i32) as usize;
    let lz = wz.rem_euclid(CHUNK_SIZE as i32) as usize;
    let ly = wy as usize;

    let chunk = world.get(cx, cz)?;
    let block = chunk.get(lx, ly, lz);

    // I fluidi sono traversabili dal raycast (niente secchi: non si minano
    // ne' si piazzano, la miniera passa attraverso l'acqua/lava)
    if block != BlockType::Air && !block.is_fluid() {
        Some(RaycastHit {
            chunk_pos: (cx, cz),
            local: (lx, ly, lz),
            world_pos: (wx, wy, wz),
            normal,
            dist,
        })
    } else {
        None
    }
}