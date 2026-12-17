// UI: font pixel 5x7 e primitive mesh in screen space (NDC)
// Nessun asset: i glifi sono una tabella di bit; per ogni riga si emette
// un quad per run di pixel accesi (poco costoso, testo leggibile)

use crate::mesher::Vertex;

// Glifi 5x7: [u8; 7] righe, bit 4..0 = colonne 0..4 (bit 4 = sinistra)
const GLYPHS: &[(char, [u8; 7])] = &[
    (' ', [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]),
    ('A', [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11]),
    ('B', [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E]),
    ('C', [0x0F, 0x10, 0x10, 0x10, 0x10, 0x10, 0x0F]),
    ('D', [0x1E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1E]),
    ('E', [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F]),
    ('F', [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10]),
    ('G', [0x0F, 0x10, 0x10, 0x17, 0x11, 0x11, 0x0F]),
    ('H', [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11]),
    ('I', [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x1F]),
    ('J', [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0C]),
    ('K', [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11]),
    ('L', [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F]),
    ('M', [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11]),
    ('N', [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11]),
    ('O', [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E]),
    ('P', [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10]),
    ('Q', [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D]),
    ('R', [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11]),
    ('S', [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E]),
    ('T', [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04]),
    ('U', [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E]),
    ('V', [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04]),
    ('W', [0x11, 0x11, 0x11, 0x15, 0x15, 0x15, 0x0A]),
    ('X', [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11]),
    ('Y', [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04]),
    ('Z', [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F]),
    ('0', [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E]),
    ('1', [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E]),
    ('2', [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F]),
    ('3', [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E]),
    ('4', [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02]),
    ('5', [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E]),
    ('6', [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E]),
    ('7', [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08]),
    ('8', [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E]),
    ('9', [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x01, 0x0E]),
    ('.', [0x00, 0x00, 0x00, 0x00, 0x00, 0x06, 0x06]),
    (',', [0x00, 0x00, 0x00, 0x00, 0x00, 0x06, 0x0C]),
    (':', [0x00, 0x06, 0x06, 0x00, 0x06, 0x06, 0x00]),
    ('!', [0x04, 0x04, 0x04, 0x04, 0x04, 0x00, 0x04]),
    ('?', [0x0E, 0x11, 0x01, 0x02, 0x04, 0x00, 0x04]),
    ('-', [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00]),
    ('\'', [0x04, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00]),
];

// Glifo di un carattere: minuscolo -> maiuscolo; sconosciuto -> spazio
pub fn glyph(c: char) -> [u8; 7] {
    let c = if c.is_ascii_lowercase() {
        c.to_ascii_uppercase()
    } else {
        c
    };
    GLYPHS
        .iter()
        .find(|(g, _)| *g == c)
        .map(|(_, rows)| *rows)
        .unwrap_or([0x00; 7])
}

// Larghezza del testo in pixel: 6*scale per carattere (-1 per l'ultima spaziatura)
pub fn text_width(text: &str, scale: f32) -> f32 {
    let n = text.chars().count();
    if n == 0 {
        0.0
    } else {
        (n as f32 * 6.0 - 1.0) * scale
    }
}

// Quad in pixel screen space convertito in NDC (x=2*px/w-1, y=1-2*py/h)
pub fn push_quad(
    verts: &mut Vec<Vertex>,
    idx: &mut Vec<u32>,
    w: u32,
    h: u32,
    x: f32,
    y: f32,
    qw: f32,
    qh: f32,
    color: [f32; 3],
) {
    let corners = [
        [x, y],
        [x + qw, y],
        [x + qw, y + qh],
        [x, y + qh],
    ];
    let base = verts.len() as u32;
    for [cx, cy] in corners {
        verts.push(Vertex {
            position: [2.0 * cx / w as f32 - 1.0, 1.0 - 2.0 * cy / h as f32, 0.0],
            color,
        });
    }
    idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

// Testo in pixel: (x, y) = angolo in alto a sinistra; un quad per run di bit accesi
pub fn push_text(
    verts: &mut Vec<Vertex>,
    idx: &mut Vec<u32>,
    w: u32,
    h: u32,
    text: &str,
    x: f32,
    y: f32,
    scale: f32,
    color: [f32; 3],
) {
    let mut cx = x;
    for ch in text.chars() {
        let g = glyph(ch);
        for row in 0..7usize {
            let bits = g[row];
            let mut col = 0u32;
            while col < 5 {
                if bits & (1 << (4 - col)) != 0 {
                    let start = col;
                    while col < 5 && bits & (1 << (4 - col)) != 0 {
                        col += 1;
                    }
                    push_quad(
                        verts,
                        idx,
                        w,
                        h,
                        cx + start as f32 * scale,
                        y + row as f32 * scale,
                        (col - start) as f32 * scale,
                        scale,
                        color,
                    );
                } else {
                    col += 1;
                }
            }
        }
        cx += 6.0 * scale;
    }
}

// Hit test: punto (px) dentro un rettangolo [x, y, w, h]
pub fn point_in(px: f32, py: f32, r: [f32; 4]) -> bool {
    px >= r[0] && px < r[0] + r[2] && py >= r[1] && py < r[1] + r[3]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lowercase_maps_to_uppercase_glyph() {
        assert_eq!(glyph('a'), glyph('A'));
        assert_ne!(glyph('A'), [0x00; 7]);
        // carattere sconosciuto -> spazio
        assert_eq!(glyph('*'), glyph(' '));
    }

    #[test]
    fn text_width_matches_advance() {
        assert_eq!(text_width("ABC", 2.0), (3.0 * 6.0 - 1.0) * 2.0);
        assert_eq!(text_width("", 3.0), 0.0);
    }

    #[test]
    fn push_text_emits_one_quad_per_run() {
        // "A": righe 0x0E(1 run), 0x11(2), 0x11(2), 0x1F(1), 0x11(2), 0x11(2), 0x11(2) = 12 quad
        let mut v = Vec::new();
        let mut i = Vec::new();
        push_text(&mut v, &mut i, 800, 600, "A", 10.0, 10.0, 1.0, [1.0, 1.0, 1.0]);
        assert_eq!(v.len(), 48);
        assert_eq!(i.len(), 72);
    }

    #[test]
    fn point_in_rect_boundaries() {
        let r = [10.0, 20.0, 100.0, 50.0];
        assert!(point_in(10.0, 20.0, r));
        assert!(point_in(109.9, 69.9, r));
        assert!(!point_in(110.0, 20.0, r));
        assert!(!point_in(10.0, 70.0, r));
    }
}