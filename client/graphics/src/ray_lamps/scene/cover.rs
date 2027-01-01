//! 将潜在遮挡格划成实心盒，碎块太多时用每个小块的保守外框。
use crate::grid::{occupied, CELLS, LAMP_ONLY, SHAPED};

pub(super) const MAX_BOXES: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Bounds {
    pub(super) low: [u8; 3],
    pub(super) high: [u8; 3],
}

impl Bounds {
    fn at(self, base: [u8; 3]) -> Self {
        Self {
            low: std::array::from_fn(|i| self.low[i] + base[i]),
            high: std::array::from_fn(|i| self.high[i] + base[i]),
        }
    }
}

pub(super) struct Cover {
    pub(super) boxes: Vec<Bounds>,
    pub(super) walls: u16,
    solid: [u64; 64],
}

impl Cover {
    pub(super) fn solid(&self, [x, y, z]: [usize; 3]) -> bool {
        let (brick, local) = slot(x, y, z);
        self.solid[brick] & (1 << local) != 0
    }
}

pub(super) fn can_block(cell: u32) -> bool {
    occupied(cell) && (cell & SHAPED) != LAMP_ONLY
}

pub(super) fn solid(cell: u32) -> bool {
    occupied(cell) && cell & SHAPED == 0
}

fn slot(x: usize, y: usize, z: usize) -> (usize, usize) {
    (
        x / 4 + z / 4 * 4 + y / 4 * 16,
        x % 4 + z % 4 * 4 + y % 4 * 16,
    )
}

pub(super) fn cover(cells: &[u32; CELLS]) -> Cover {
    let mut bricks = [0u64; 64];
    let mut solids = [0u64; 64];
    for (i, &cell) in cells
        .iter()
        .enumerate()
        .filter(|(_, cell)| can_block(**cell))
    {
        let [x, y, z] = [i % 16, i / 256, i / 16 % 16];
        let (brick, local) = slot(x, y, z);
        bricks[brick] |= 1u64 << local;
        if solid(cell) {
            solids[brick] |= 1u64 << local;
        }
    }
    let mut tight = Vec::new();
    let mut coarse = Vec::new();
    let mut walls = 0;
    for (i, bits) in bricks
        .into_iter()
        .enumerate()
        .filter(|(_, bits)| *bits != 0)
    {
        let base = [i % 4, i / 16, i / 4 % 4].map(|v| v as u8 * 4);
        let outer = enclosing(bits);
        let bounds = outer.at(base);
        coarse.push(bounds);
        let [lo, hi] = [bounds.low[1], bounds.high[1]];
        if hi - lo >= 2 {
            walls |= ((1u32 << hi) - (1u32 << lo)) as u16;
        }
        if tight.len() <= MAX_BOXES {
            if bits == box_mask(outer) {
                tight.push(bounds);
            } else {
                partition(bits, base, &mut tight);
            }
        }
    }
    // 每个盒都留在自己的 4³ 小块内，射线原有的最大出口距离仍然成立。
    let boxes = if tight.len() <= MAX_BOXES {
        tight
    } else {
        coarse
    };
    Cover {
        boxes,
        walls,
        solid: solids,
    }
}

fn enclosing(bits: u64) -> Bounds {
    const PLANES: [u64; 3] = [
        0x1111_1111_1111_1111,
        0x0000_0000_0000_ffff,
        0x000f_000f_000f_000f,
    ];
    let touched = |a: usize, i: u8| bits & (PLANES[a] << (i * [1, 16, 4][a])) != 0;
    Bounds {
        low: std::array::from_fn(|a| (0..4).find(|&i| touched(a, i)).unwrap()),
        high: std::array::from_fn(|a| (0..4).rev().find(|&i| touched(a, i)).unwrap() + 1),
    }
}

fn box_mask(b: Bounds) -> u64 {
    let row = (1u64 << b.high[0]) - (1u64 << b.low[0]);
    let mut bits = 0;
    for y in b.low[1]..b.high[1] {
        for z in b.low[2]..b.high[2] {
            bits |= row << (z * 4 + y * 16);
        }
    }
    bits
}

fn partition(mut bits: u64, base: [u8; 3], out: &mut Vec<Bounds>) {
    while bits != 0 && out.len() <= MAX_BOXES {
        let i = bits.trailing_zeros() as u8;
        let low = [i % 4, i / 16, i / 4 % 4];
        let mut b = Bounds {
            low,
            high: low.map(|v| v + 1),
        };
        for axis in [0, 2, 1] {
            while b.high[axis] < 4 {
                b.high[axis] += 1;
                let mask = box_mask(b);
                if bits & mask != mask {
                    b.high[axis] -= 1;
                    break;
                }
            }
        }
        bits &= !box_mask(b);
        out.push(b.at(base));
    }
}
