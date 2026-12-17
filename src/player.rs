// Player: posizione, velocità, collisioni AABB, gravità, nuoto

use crate::chunk::{BlockType, CHUNK_SIZE};
use crate::world::World;
use glam::Vec3;

pub struct Player {
    pub position: Vec3,
    pub velocity: Vec3,
    pub on_ground: bool,
    // Volo creativo: nessuna gravita, la vy e' gestita dall'esterno (spazio/shift)
    pub fly: bool,
    // Nuoto: il busto (piedi + testa) e' in acqua; aggiornato a ogni passo
    pub in_water: bool,
}

impl Player {
    pub fn new() -> Self {
        Self {
            position: Vec3::new(8.0, 5.0, 8.0),
            velocity: Vec3::ZERO,
            on_ground: false,
            fly: false,
            in_water: false,
        }
    }

    // Ritorna la velocita di impatto (negativa) se si atterra su un blocco, altrimenti None
    pub fn update(&mut self, world: &World, dt: f32) -> Option<f32> {
        // Nuoto: busto (piedi + testa) in acqua o lava
        let fluid_at = |y: f32| world.fluid_at(self.position.x, y, self.position.z);
        self.in_water = [0.5, 1.2]
            .iter()
            .any(|&dy| fluid_at(self.position.y + dy).is_some_and(|b| b == BlockType::Water));
        let in_lava = [0.5, 1.2]
            .iter()
            .any(|&dy| fluid_at(self.position.y + dy).is_some_and(|b| b == BlockType::Lava));

        // Gravita (disattivata in volo creativo); in acqua ridotta: si affonda piano
        if !self.fly {
            let g = if self.in_water { 9.81 * 0.3 } else { 9.81 };
            self.velocity.y -= g * dt;
        }

        // Resistenza dei fluidi: l'acqua rallenta il movimento orizzontale,
        // la lava molto di piu' (nessun danno: la salute da lava e' rimandata)
        if !self.fly && (self.in_water || in_lava) {
            let drag = if in_lava { 8.0 } else { 3.0 };
            let f = (1.0 - drag * dt).max(0.0);
            self.velocity.x *= f;
            self.velocity.z *= f;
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
                // Solidi: opachi + vetro (aria e torcia no)
                return chunk.get(lx, ly, lz).is_solid();
            }
        }
        false
    }

    pub fn jump(&mut self) {
        if self.in_water {
            // Nuoto: tenere spazio sale gradatamente
            self.velocity.y = 3.0;
        } else if self.on_ground {
            self.velocity.y = 5.0; // salto
            self.on_ground = false;
        }
    }
}