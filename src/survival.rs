// Sopravvivenza: vita, fame, danno, morte, respawn

pub const MAX_HEALTH: f32 = 20.0;
pub const MAX_HUNGER: f32 = 20.0;

pub struct Survival {
    pub health: f32,
    pub hunger: f32,
    pub dead: bool,
}

impl Survival {
    pub fn new() -> Self {
        Self {
            health: MAX_HEALTH,
            hunger: MAX_HUNGER,
            dead: false,
        }
    }

    // Decay fame + starvation/regen. moving = il player si muove (fame cala piu in fretta)
    pub fn update(&mut self, dt: f32, moving: bool) {
        if self.dead {
            return;
        }

        self.hunger -= dt * if moving { 0.15 } else { 0.03 };
        if self.hunger < 0.0 {
            self.hunger = 0.0;
        }

        if self.hunger <= 0.0 {
            // Starvation
            self.health -= dt * 0.5;
        } else if self.hunger >= 16.0 && self.health < MAX_HEALTH {
            // Regen da fame alta
            self.health += dt * 0.5;
        }

        if self.health > MAX_HEALTH {
            self.health = MAX_HEALTH;
        }
        if self.health <= 0.0 {
            self.health = 0.0;
            self.dead = true;
        }
    }

    pub fn damage(&mut self, amount: f32) {
        if self.dead {
            return;
        }
        self.health -= amount;
        if self.health <= 0.0 {
            self.health = 0.0;
            self.dead = true;
        }
    }

    pub fn respawn(&mut self) {
        self.health = MAX_HEALTH;
        self.hunger = MAX_HUNGER;
        self.dead = false;
    }
}