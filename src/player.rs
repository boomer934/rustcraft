// Player: posizione, velocità, collisioni AABB, gravità

use crate::chunk::CHUNK_SIZE;
use crate::world::World;
use glam::Vec3;

pub struct Player {
    pub position: Vec3,
    pub velocity: Vec3,
    pub on_ground: bool,
    // Volo creativo: nessuna gravita, la vy e' gestita dall'esterno (spazio/shift)
    pub fly: bool,
}

impl Player {
    pub fn new() -> Self {
        Self {
            position: Vec3::new(8.0, 5.0, 8.0),
            velocity: Vec3::ZERO,
            on_ground: false,
            fly: false,
        }
    }

    // Ritorna la velocita di impatto (negativa) se si atterra su un blocco, altrimenti None
    pub fn update(&mut self, world: &World, dt: f32) -> Option<f32> {
        // Gravita (disattivata in volo creativo)
        if !self.fly {
            self.velocity.y -= 9.81 * dt;
        }

        // Applica velocità
        let new_pos = self.position + self.velocity * dt;

        // Collisione semplice: verifica se la nuova posizione è dentro un blocco solido
        let mut impact: Option<f32> = None;
        if !self.collides(world, new_pos) {
            self.position = new_pos;
        } else {
            // Collisione: ferma la velocità in quella direzione
            self.velocity.x = 0.0;
            self.velocity.z = 0.0;
            if self.velocity.y < 0.0 {
                impact = Some(self.velocity.y);
                self.on_ground = true;
                self.velocity.y = 0.0;
            }
        }

        // Reset on_ground se non ci sono blocchi sotto
        let below = self.position - Vec3::Y * 0.1;
        if self.is_solid(world, below.x, below.y, below.z) {
            self.on_ground = true;
        } else {
            self.on_ground = false;
        }

        impact
    }

    fn collides(&self, world: &World, pos: Vec3) -> bool {
        // AABB player: 0.6x1.8x0.6 (larghezza x altezza x larghezza)
        let half_width = 0.3;
        let height = 1.8;

        // Check 8 angoli dell'AABB
        for dx in [-half_width, half_width] {
            for dz in [-half_width, half_width] {
                for dy in [0.0, height] {
                    let check = pos + Vec3::new(dx, dy, dz);
                    if self.is_solid(world, check.x, check.y, check.z) {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn is_solid(&self, world: &World, x: f32, y: f32, z: f32) -> bool {
        let cx = (x / CHUNK_SIZE as f32).floor() as i32;
        let cz = (z / CHUNK_SIZE as f32).floor() as i32;

        if let Some(chunk) = world.get(cx, cz) {
            let lx = (x - cx as f32 * CHUNK_SIZE as f32) as usize;
            let ly = y as usize;
            let lz = (z - cz as f32 * CHUNK_SIZE as f32) as usize;

            if lx < CHUNK_SIZE && ly < CHUNK_SIZE && lz < CHUNK_SIZE {
                // Solo i blocchi opachi sono solidi (aria e torcia no)
                return chunk.get(lx, ly, lz).is_opaque();
            }
        }
        false
    }

    pub fn jump(&mut self) {
        if self.on_ground {
            self.velocity.y = 5.0; // salto
            self.on_ground = false;
        }
    }
}