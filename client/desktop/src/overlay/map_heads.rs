//! 地图上的生物头像：每种 8×8 像素，自己画。没画过的种类退回圆点。

use egui::{Color32, Mesh, Painter, Pos2, Rect, Shape};

/// 一个头像：调色板和八行像素。`.` 透明，其余字符是调色板下标 `0..`。
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Head {
    colors: &'static [u32],
    rows: [&'static str; 8],
}

macro_rules! head {
    ($($c:literal),+; $($r:literal),+) => {
        &Head { colors: &[$($c),+], rows: [$($r),+] }
    };
}

const HOUND: &Head = head!(0xc08a4e, 0xecd9b4, 0x1c1a18, 0x3b2a22;
    "33....33", "33000033", "00000000", "02000020", "00111100", "00133100", "00111100", "..1111..");
const DAIRY: &Head = head!(0xe8e0cf, 0xd99c94, 0x1c1a18, 0x6e4a34, 0xcdb98a;
    "4......4", "43300004", ".330000.", "02300020", "00000000", "01111110", "01211210", "01111110");
const MOUNT: &Head = head!(0xe8e0cf, 0xd99c94, 0x1c1a18, 0x6e4a34, 0xcdb98a, 0xa8432c;
    "4......4", "45555554", ".000000.", "02000020", "00000000", "01111110", "01211210", "01111110");
const FOWL: &Head = head!(0xece6da, 0xc9402e, 0x1c1a18, 0xe59a2c;
    "...11...", "..1111..", ".000000.", "02000020", "00033000", "00333300", "00011000", ".001100.");
const FLEECE: &Head = head!(0xf0ede5, 0xdec7ae, 0x221c18;
    ".000000.", "00000000", "00111100", "01211210", "01111110", "01111110", "00122100", ".001100.");
const SWINE: &Head = head!(0xe0a39a, 0xc47d76, 0x1c1a18;
    "11....11", "10000001", "00000000", "02000020", "00111100", "01211210", "00111100", ".000000.");
const BOAR: &Head = head!(0x6b4f3b, 0x8c6a50, 0x1c1a18, 0xeee6d2;
    "00....00", "00000000", "00000000", "02000020", "00111100", "31211213", "33111133", ".000000.");
const HARE: &Head = head!(0xb59a7a, 0xe0c0b0, 0x1c1a18;
    ".00..00.", ".01..10.", ".01..10.", ".000000.", "02000020", "00011000", "00000000", ".000000.");
const ELK: &Head = head!(0x9aa4ae, 0xe4e8ec, 0x1c1a18, 0xcdb98a;
    "3.3..3.3", ".33..33.", "..3..3..", ".000000.", "02000020", "00000000", ".011110.", "..1221..");
const CAVY: &Head = head!(0xa0703f, 0xc9a374, 0x17120e, 0x4a3424;
    "........", "33....33", "00000000", "00000000", "02000020", "00111100", "00133100", ".001100.");
const BEETLE: &Head = head!(0x3f8c8a, 0x8ff0ff, 0x1c1a18;
    "2......2", ".2....2.", "..0000..", ".011110.", "02010020", "00011000", ".000000.", "..2..2..");
const SLOTH: &Head = head!(0x8a7a55, 0xd8caa0, 0x1c1a18, 0x4d6b3a;
    ".333333.", "33000033", "00111100", "01211210", "02111120", "01122110", "00111100", ".000000.");
const VILLAGER: &Head = head!(0x5a3d28, 0xd7a67c, 0x1c1a18, 0xb07a55, 0x3f7a4a;
    ".444444.", "44444444", "11111111", "10011001", "12111121", "11133111", "11133111", "11111111");
const WANDERER: &Head = head!(0x6f8a5a, 0x4d6340, 0xff5a3c, 0x2d3326, 0x3b3f52;
    ".444444.", "44444444", "00000000", "03300330", "02300320", "00011000", "00333300", ".000000.");
const CRAWLER: &Head = head!(0x5b4a6e, 0x2f2539, 0xff5a3c;
    "........", "..0000..", ".000000.", "02000020", "00200200", "00000000", "10111101", "1.1..1.1");
const SLINGER: &Head = head!(0x8b6b45, 0x5a432c, 0xffc23c, 0xd9d2c0;
    "..3333..", ".333333.", "00000000", "01100110", "02100120", "00000000", "00111100", ".000000.");
const BURROWER: &Head = head!(0x7a5a48, 0xc9907c, 0x1c1a18, 0xe8ddc4;
    "........", ".000000.", "00000000", "02000020", "00011000", "00111100", "03030303", "33.33.33");
const LURKER: &Head = head!(0x2f3b36, 0x1b2320, 0x9dff6a;
    "0......0", "00....00", "00000000", "01100110", "02200220", "00000000", ".010010.", "..0000..");
const GLIDER: &Head = head!(0x7d8fa6, 0x4f6078, 0xffd23c, 0x1c1a18;
    "1......1", "11.00.11", "11000011", "10200201", "10000001", "...33...", "...00...", "........");
const SHOCKER: &Head = head!(0xc7a555, 0x6f6a5e, 0x8ff0ff, 0xb4673a;
    "..2..2..", "...22...", ".111111.", "00000000", "02200220", "00000000", "03333330", ".000000.");
const BLINKER: &Head = head!(0x2d2547, 0x191428, 0xd59bff, 0x7a62b4;
    "3......3", "33000033", "00000000", "00000000", "02200220", "00000000", "00111100", ".000000.");

/// 按种类名取头像。同一种的变体（`_dash`、`_ranged` 之类）用本种的。
pub(crate) fn head_of(kind: &str) -> Option<&'static Head> {
    let n = kind.strip_prefix("base:").unwrap_or(kind);
    let is = |base: &str| {
        n.strip_prefix(base)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('_'))
    };
    [
        ("fauna_work_hound", HOUND),
        ("animal_dairy", DAIRY),
        ("mount", MOUNT),
        ("animal_fowl", FOWL),
        ("animal_fleece", FLEECE),
        ("fauna_sheep", FLEECE),
        ("animal_swine", SWINE),
        ("fauna_boar", BOAR),
        ("mob_boar", BOAR),
        ("fauna_hare", HARE),
        ("fauna_marsh_cavy", CAVY),
        ("fauna_snow_elk", ELK),
        ("fauna_crystal_beetle", BEETLE),
        ("fauna_vine_sloth", SLOTH),
        ("villager", VILLAGER),
        ("mob_wanderer", WANDERER),
        ("mob_crawler", CRAWLER),
        ("mob_slinger", SLINGER),
        ("mob_burrower", BURROWER),
        ("mob_lurker", LURKER),
        ("mob_glider", GLIDER),
        ("mob_shocker", SHOCKER),
        ("mob_blinker", BLINKER),
    ]
    .into_iter()
    .find(|(base, _)| is(base))
    .map(|(_, head)| head)
}

fn rgb(c: u32) -> Color32 {
    let [_, r, g, b] = c.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

impl Head {
    /// 以 `at` 为中心画，边长 `side` 点，外面套一圈 `frame` 色的边。像素对齐到屏幕像素。
    pub(crate) fn draw(&self, p: &Painter, at: Pos2, side: f32, frame: Color32) {
        let ppp = p.ctx().pixels_per_point();
        let texel = (side / 8. * ppp).round().max(1.) / ppp;
        let snap = |v: f32| (v * ppp).round() / ppp;
        let min = Pos2::new(snap(at.x - texel * 4.), snap(at.y - texel * 4.));
        let whole = Rect::from_min_size(min, egui::Vec2::splat(texel * 8.));
        let mut mesh = Mesh::default();
        mesh.add_colored_rect(whole.expand(texel), frame);
        for (y, row) in self.rows.iter().enumerate() {
            for (x, ch) in row.chars().enumerate() {
                let color = ch.to_digit(10).and_then(|i| self.colors.get(i as usize));
                if let Some(&color) = color {
                    let corner = min + egui::vec2(x as f32, y as f32) * texel;
                    let cell = Rect::from_min_size(corner, egui::Vec2::splat(texel));
                    mesh.add_colored_rect(cell, rgb(color));
                }
            }
        }
        p.add(Shape::mesh(mesh));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_head_is_eight_by_eight_with_known_colors() {
        for head in [
            HOUND, DAIRY, MOUNT, FOWL, FLEECE, SWINE, BOAR, HARE, ELK, BEETLE, SLOTH, VILLAGER,
            WANDERER, CRAWLER, SLINGER, BURROWER, LURKER, GLIDER, SHOCKER, BLINKER,
        ] {
            for row in head.rows {
                assert_eq!(row.len(), 8, "{row}");
                for ch in row.chars().filter(|c| !matches!(c, '.' | ' ')) {
                    let i = ch.to_digit(10).expect("digit") as usize;
                    assert!(i < head.colors.len(), "{row}");
                }
            }
        }
    }

    #[test]
    fn variants_share_their_species_head() {
        assert_eq!(head_of("base:mob_wanderer_ranged"), Some(WANDERER));
        assert_eq!(head_of("base:mount"), Some(MOUNT));
        assert_eq!(head_of("base:boat"), None);
    }
}
