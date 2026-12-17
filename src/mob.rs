// Mob base: spawn, AI wander semplice, fisica gravita + collisioni

use crate::world::World;
use glam::Vec3;

// PRNG semplice (LCG) per evitare dipendenze extra
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next_f32(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as f32) / ((1u32 << 24) as f32)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MobKind {
    Pig,
}

impl MobKind {
    pub fn color(self) -> [f32; 3] {
        match self {
            MobKind::Pig => [0.9, 0.6, 0.6],
        }
    }

    // Dimensione del mob (larghezza, altezza, larghezza)
    pub fn size(self) -> Vec3 {
        match self {
            MobKind::Pig => Vec3::new(0.9, 0.9, 0.9),
        }
    }

    pub fn health(self) -> i32 {
        match self {
            MobKind::Pig => 4,
        }
    }
}

pub struct Mob {
    pub kind: MobKind,
    pub position: Vec3, // piedi del mob
    pub velocity: Vec3,
    pub health: i32,
    pub on_ground: bool,
    wander_timer: f32,
    wander_dir: Vec3, // orizzontale normalizzato o ZERO
}

impl Mob {
    pub fn new(kind: MobKind, position: Vec3, rng: &mut Rng) -> Self {
        Self {
            kind,
            position,
            velocity: Vec3::ZERO,
            health: kind.health(),
            on_ground: false,
            wander_timer: rng.next_f32() * 2.0,
            wander_dir: Vec3::ZERO,
        }
    }

    // Danno: ritorna true se il mob e' morto
    pub fn damage(&mut self, amount: i32) -> bool {
        self.health -= amount;
        self.health <= 0
    }

    pub fn update(&mut self, world: &World, dt: f32, rng: &mut Rng) {
        // AI wander: ogni pochi secondi scegli una direzione casuale (o fermati)
        self.wander_timer -= dt;
        if self.wander_timer <= 0.0 {
            self.wander_timer = 2.0 + rng.next_f32() * 3.0;
            if rng.next_f32() < 0.6 {
                let angle = rng.next_f32() * std::f32::consts::TAU;
                self.wander_dir = Vec3::new(angle.cos(), 0.0, angle.sin());
            } else {
                self.wander_dir = Vec3::ZERO;
            }
        }

        // Velocita orizzontale
        self.velocity.x = self.wander_dir.x * 1.2;
        self.velocity.z = self.wander_dir.z * 1.2;

        // Gravita
        self.velocity.y -= 9.81 * dt;

        let size = self.kind.size();
        let new_pos = self.position + self.velocity * dt;

        // Collisione orizzontale: se il blocco ai piedi e' solido, fermati
        let feet_xz = Vec3::new(new_pos.x, self.position.y, new_pos.z);
        if world.is_solid_box(feet_xz, size) {
            self.velocity.x = 0.0;
            self.velocity.z = 0.0;
        } else {
            self.position.x = new_pos.x;
            self.position.z = new_pos.z;
        }

        // Collisione verticale
        let below = Vec3::new(self.position.x, new_pos.y - 0.05, self.position.z);
        if self.velocity.y < 0.0 && world.is_solid_box(below, size) {
            self.position.y = new_pos.y.ceil(); // appoggia sulla superficie del blocco
            self.velocity.y = 0.0;
            self.on_ground = true;
        } else {
            self.position.y = new_pos.y;
            self.on_ground = false;
        }
    }
}

// Intersezione ray-AABB (slab method): distanza del primo hit entro max_dist, o None
pub fn ray_hits_mob(origin: Vec3, direction: Vec3, mob: &Mob, max_dist: f32) -> Option<f32> {
    let dir = direction.normalize();
    let size = mob.kind.size();
    let min = mob.position;
    let max = mob.position + size;

    let mut tmin = 0.0f32;
    let mut tmax = f32::INFINITY;

    for (o, d, mn, mx) in [
        (origin.x, dir.x, min.x, max.x),
        (origin.y, dir.y, min.y, max.y),
        (origin.z, dir.z, min.z, max.z),
    ] {
        if d.abs() < 1e-6 {
            if o < mn || o > mx {
                return None;
            }
        } else {
            let mut t1 = (mn - o) / d;
            let mut t2 = (mx - o) / d;
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
            }
            tmin = tmin.max(t1);
            tmax = tmax.min(t2);
            if tmin > tmax {
                return None;
            }
        }
    }

    if tmax < 0.0 || tmin > max_dist {
        return None;
    }
    Some(tmin.max(0.0))
}