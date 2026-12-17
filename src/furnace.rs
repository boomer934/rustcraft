// Furnace base: recipes di fusione, carburante e stato per furnace.
// Lo stato vive nel World (furnaces: HashMap per coordinate mondo): ogni
// blocco furnace ha il suo contenuto, indipendente dagli altri.

use crate::inventory::{Item, ItemStack, MAX_STACK};

// Secondi per fondere un item
pub const SMELT_TIME: f32 = 4.0;

// Ricetta di fusione: item -> risultato (None = non fusibile)
pub fn smelt_result(item: Item) -> Option<Item> {
    match item {
        Item::Sand => Some(Item::Glass),
        Item::Wood => Some(Item::Charcoal),
        Item::Porkchop => Some(Item::CookedPorkchop),
        _ => None,
    }
}

// Secondi di combustione di un item come carburante (None = non brucia)
pub fn fuel_seconds(item: Item) -> Option<f32> {
    match item {
        Item::Wood => Some(8.0),
        Item::Planks => Some(2.0),
        Item::Charcoal => Some(12.0),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FurnaceState {
    pub input: Option<ItemStack>,
    pub fuel: Option<ItemStack>,
    pub output: Option<ItemStack>,
    // Progresso della fusione corrente (0..SMELT_TIME)
    pub progress: f32,
    // Secondi di carburante rimasti (0 = spento)
    pub burn_left: f32,
}

impl FurnaceState {
    pub fn new() -> Self {
        Self {
            input: None,
            fuel: None,
            output: None,
            progress: 0.0,
            burn_left: 0.0,
        }
    }

    // Si puo' fondere: input fusibile e output non pieno (o vuoto)
    fn can_smelt(&self) -> bool {
        let Some(inp) = self.input else {
            return false;
        };
        let Some(result) = smelt_result(inp.item) else {
            return false;
        };
        match self.output {
            None => true,
            Some(out) => out.item == result && out.count < MAX_STACK,
        }
    }

    // Avanza la furnace di dt secondi: accende il carburante se serve,
    // consuma fuel, somma il progresso e al traguardo consuma l'input
    // e produce l'output. Senza fuel o con output pieno: in pausa.
    pub fn tick(&mut self, dt: f32) {
        // Accensione: solo se c'e' qualcosa da fondere e il fuel e' finito
        if self.burn_left <= 0.0 && self.can_smelt() {
            if let Some(f) = self.fuel {
                if let Some(sec) = fuel_seconds(f.item) {
                    self.burn_left = sec;
                    self.fuel = if f.count > 1 {
                        Some(ItemStack {
                            item: f.item,
                            count: f.count - 1,
                        })
                    } else {
                        None
                    };
                }
            }
        }
        if self.burn_left <= 0.0 {
            return;
        }
        // Un tick avanza solo se il fuel copre tutto il dt: se il fuel si
        // esaurisce a meta', la fusione resta in pausa col suo progresso
        if self.burn_left < dt {
            self.burn_left = 0.0;
            return;
        }
        self.burn_left -= dt;
        if !self.can_smelt() {
            return;
        }
        self.progress += dt;
        if self.progress < SMELT_TIME {
            return;
        }
        self.progress -= SMELT_TIME;
        // Il risultato va calcolato prima di consumare l'input
        let result = self.input.and_then(|s| smelt_result(s.item));
        if let Some(result) = result {
            match self.output {
                None => {
                    self.output = Some(ItemStack {
                        item: result,
                        count: 1,
                    })
                }
                Some(out) if out.item == result => {
                    let mut o = out;
                    o.count += 1;
                    self.output = Some(o);
                }
                _ => {}
            }
        }
        // Consuma 1 unita di input
        if let Some(mut inp) = self.input {
            inp.count -= 1;
            self.input = if inp.count > 0 { Some(inp) } else { None };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stack(item: Item, count: u32) -> Option<ItemStack> {
        Some(ItemStack { item, count })
    }

    #[test]
    fn smelt_recipes() {
        assert_eq!(smelt_result(Item::Sand), Some(Item::Glass));
        assert_eq!(smelt_result(Item::Wood), Some(Item::Charcoal));
        assert_eq!(smelt_result(Item::Porkchop), Some(Item::CookedPorkchop));
        assert_eq!(smelt_result(Item::Stone), None);
        assert_eq!(smelt_result(Item::Planks), None);
    }

    #[test]
    fn fuel_values() {
        assert_eq!(fuel_seconds(Item::Wood), Some(8.0));
        assert_eq!(fuel_seconds(Item::Planks), Some(2.0));
        assert_eq!(fuel_seconds(Item::Charcoal), Some(12.0));
        assert_eq!(fuel_seconds(Item::Stone), None);
        assert_eq!(fuel_seconds(Item::Stick), None);
    }

    #[test]
    fn tick_without_fuel_does_nothing() {
        let mut f = FurnaceState::new();
        f.input = stack(Item::Sand, 3);
        f.tick(SMELT_TIME * 2.0);
        assert_eq!(f.input, stack(Item::Sand, 3));
        assert_eq!(f.output, None);
        assert_eq!(f.progress, 0.0);
    }

    #[test]
    fn tick_smelts_with_fuel() {
        let mut f = FurnaceState::new();
        f.input = stack(Item::Sand, 2);
        f.fuel = stack(Item::Wood, 1); // 8 secondi: bastano per 2 fusioni
        f.tick(SMELT_TIME); // esattamente 4 s: il primo item e' fuori
        assert_eq!(f.input, stack(Item::Sand, 1));
        assert_eq!(f.output, stack(Item::Glass, 1));
        assert!(f.burn_left > 0.0); // il fuel e' ancora in corso
        f.tick(SMELT_TIME);
        assert_eq!(f.input, None);
        assert_eq!(f.output, stack(Item::Glass, 2));
        // Fuel consumato all'accensione, non a ogni tick
        assert_eq!(f.fuel, None);
    }

    #[test]
    fn tick_pauses_when_output_full() {
        let mut f = FurnaceState::new();
        f.input = stack(Item::Sand, 5);
        f.fuel = stack(Item::Charcoal, 1); // 12 s
        f.output = stack(Item::Glass, MAX_STACK);
        f.tick(SMELT_TIME * 3.0); // 12 s: tutto il fuel del charcoal
        // Output pieno: niente fusione, ma il fuel si e' bruciato lo stesso
        assert_eq!(f.input, stack(Item::Sand, 5));
        assert_eq!(f.output, stack(Item::Glass, MAX_STACK));
        assert_eq!(f.burn_left, 0.0);
    }

    #[test]
    fn progress_survives_fuel_gaps() {
        let mut f = FurnaceState::new();
        f.input = stack(Item::Sand, 3);
        f.fuel = stack(Item::Wood, 1); // 8 s = 2 fusioni complete
        f.tick(2.0);
        assert_eq!(f.progress, 2.0);
        // Fuel finito a meta': la fusione resta in pausa col suo progresso
        f.tick(10.0);
        assert_eq!(f.burn_left, 0.0);
        assert_eq!(f.progress, 2.0);
        assert_eq!(f.output, None);
        // Nuovo fuel: si riprende dal progresso
        f.fuel = stack(Item::Wood, 1);
        f.tick(2.0); // 2 + 2 = 4: primo item fuori
        assert_eq!(f.output, stack(Item::Glass, 1));
        assert_eq!(f.input, stack(Item::Sand, 2));
    }
}