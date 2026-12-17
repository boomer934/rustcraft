// Crafting: recipes shaped (pattern fisso) + match sulla grid di input.
// La grid e' row-major (size x size); il match estrae il bounding box dei
// voxel non vuoti e lo confronta con il pattern della recipe.

use crate::inventory::Item;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Recipe {
    pub width: usize,
    pub height: usize,
    pub cells: &'static [Option<Item>], // width * height, row-major
    pub output: Item,
    pub count: u32,
}

pub const RECIPES: &[Recipe] = &[
    // 1 legno -> 4 tavole
    Recipe {
        width: 1,
        height: 1,
        cells: &[Some(Item::Wood)],
        output: Item::Planks,
        count: 4,
    },
    // 2 tavole verticali -> 4 bastoni
    Recipe {
        width: 1,
        height: 2,
        cells: &[Some(Item::Planks), Some(Item::Planks)],
        output: Item::Stick,
        count: 4,
    },
    // 2 tavole (riga alta) + 2 bastoni (riga bassa) -> 1 crafting table
    Recipe {
        width: 2,
        height: 2,
        cells: &[
            Some(Item::Planks),
            Some(Item::Planks),
            Some(Item::Stick),
            Some(Item::Stick),
        ],
        output: Item::CraftingTable,
        count: 1,
    },
    // 8 pietra ad anello (centro vuoto) -> 1 furnace (solo griglia 3x3)
    Recipe {
        width: 3,
        height: 3,
        cells: &[
            Some(Item::Stone),
            Some(Item::Stone),
            Some(Item::Stone),
            Some(Item::Stone),
            None,
            Some(Item::Stone),
            Some(Item::Stone),
            Some(Item::Stone),
            Some(Item::Stone),
        ],
        output: Item::Furnace,
        count: 1,
    },
];

// Match della grid (row-major, size x size) contro le recipe: estrae il
// bounding box dei voxel non vuoti e cerca una recipe con stesse dimensioni
// e stesse celle. None se la grid e' vuota o non corrisponde a nessuna recipe.
pub fn match_recipe(grid: &[Option<Item>], size: usize) -> Option<(Item, u32)> {
    let mut min_x = size;
    let mut min_y = size;
    let mut max_x = 0usize;
    let mut max_y = 0usize;
    let mut any = false;
    for y in 0..size {
        for x in 0..size {
            if grid[y * size + x].is_some() {
                any = true;
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    if !any {
        return None;
    }
    let w = max_x - min_x + 1;
    let h = max_y - min_y + 1;
    for r in RECIPES {
        if r.width != w || r.height != h {
            continue;
        }
        let mut ok = true;
        for (i, cell) in r.cells.iter().enumerate() {
            let ry = i / r.width;
            let rx = i % r.width;
            let got = grid[(min_y + ry) * size + (min_x + rx)];
            if *cell != got {
                ok = false;
                break;
            }
        }
        if ok {
            return Some((r.output, r.count));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid2x2(a: Option<Item>, b: Option<Item>, c: Option<Item>, d: Option<Item>) -> Vec<Option<Item>> {
        vec![a, b, c, d]
    }

    #[test]
    fn wood_to_planks() {
        // 1 legno in una griglia 2x2 (bounding box 1x1)
        let g = grid2x2(Some(Item::Wood), None, None, None);
        assert_eq!(match_recipe(&g, 2), Some((Item::Planks, 4)));
        // anche in una griglia 3x3
        let mut g3 = vec![None; 9];
        g3[4] = Some(Item::Wood); // centro
        assert_eq!(match_recipe(&g3, 3), Some((Item::Planks, 4)));
    }

    #[test]
    fn planks_vertical_to_sticks() {
        // 2 tavole verticali (colonna) -> 4 bastoni
        let g = grid2x2(Some(Item::Planks), None, Some(Item::Planks), None);
        assert_eq!(match_recipe(&g, 2), Some((Item::Stick, 4)));
        // orizzontale: NON e' la recipe (il pattern e' verticale)
        let h = grid2x2(Some(Item::Planks), Some(Item::Planks), None, None);
        assert_eq!(match_recipe(&h, 2), None);
    }

    #[test]
    fn table_recipe() {
        // 2 tavole in alto + 2 bastoni in basso -> 1 crafting table
        let g = grid2x2(
            Some(Item::Planks),
            Some(Item::Planks),
            Some(Item::Stick),
            Some(Item::Stick),
        );
        assert_eq!(match_recipe(&g, 2), Some((Item::CraftingTable, 1)));
        // disposizione sbagliata: niente
        let wrong = grid2x2(
            Some(Item::Stick),
            Some(Item::Stick),
            Some(Item::Planks),
            Some(Item::Planks),
        );
        assert_eq!(match_recipe(&wrong, 2), None);
    }

    #[test]
    fn empty_and_unknown_grids() {
        let empty = grid2x2(None, None, None, None);
        assert_eq!(match_recipe(&empty, 2), None);
        // item non in nessuna recipe
        let stone = grid2x2(Some(Item::Stone), None, None, None);
        assert_eq!(match_recipe(&stone, 2), None);
        // mix non riconoscibile
        let mix = grid2x2(Some(Item::Wood), Some(Item::Stone), None, None);
        assert_eq!(match_recipe(&mix, 2), None);
    }

    #[test]
    fn furnace_recipe_ring() {
        // Anello di 8 pietra in griglia 3x3 -> 1 furnace
        let mut g3 = vec![None; 9];
        for i in 0..9 {
            if i != 4 {
                g3[i] = Some(Item::Stone);
            }
        }
        assert_eq!(match_recipe(&g3, 3), Some((Item::Furnace, 1)));
        // Anello con un buco in piu': nessuna recipe
        g3[0] = None;
        assert_eq!(match_recipe(&g3, 3), None);
        // In griglia 2x2 l'anello 3x3 non entra (bounding box troppo grande)
        let g2 = grid2x2(Some(Item::Stone), Some(Item::Stone), Some(Item::Stone), Some(Item::Stone));
        assert_eq!(match_recipe(&g2, 2), None);
    }

    #[test]
    fn recipe_patterns_are_consistent() {
        for r in RECIPES {
            assert_eq!(r.cells.len(), r.width * r.height);
        }
    }
}