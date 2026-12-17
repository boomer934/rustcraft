// Drop a terra: item che cadono dal mondo, raccoglibili avvicinandosi

use crate::inventory::Item;
use crate::world::World;
use glam::Vec3;

pub const DROP_LIFETIME: f32 = 60.0;
pub const PICKUP_RADIUS: f32 = 1.5;
pub const DROP_SIZE: f32 = 0.25;

pub struct Drop {
    pub position: Vec3,
    pub velocity: Vec3,
    pub item: Item,
    pub age: f32,
}

impl Drop {
    pub fn new(item: Item, position: Vec3) -> Self {
        Self {
            position,
            velocity: Vec3::new(0.0, 1.5, 0.0), // piccola pop verso l'alto
            item,
            age: 0.0,
        }
    }

    pub fn update(&mut self, world: &World, dt: f32) {
        self.age += dt;
        self.velocity.y -= 9.81 * dt;
        let new_pos = self.position + self.velocity * dt;
        let size = Vec3::splat(DROP_SIZE);
        // Atterraggio: se scende e il blocco sotto e' solido, appoggia sulla superficie
        if self.velocity.y < 0.0 && world.is_solid_box(self.position - Vec3::Y * 0.05, size) {
            self.position.y = new_pos.y.ceil();
            self.velocity.y = 0.0;
        } else {
            self.position = new_pos;
        }
    }
}