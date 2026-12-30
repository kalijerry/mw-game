//! 缓存着色器需要的高度、树和颜色编码。

use super::{level_of, Cell};

const TREE_BITS: u32 = 29;
const TREE_MASK: u32 = (1 << TREE_BITS) - 1;

#[derive(Clone, Copy)]
pub(super) struct PackedCell {
    pub(super) ground: [u16; 2],
    pub(super) color: [u8; 4],
    pub(super) bed: [u8; 4],
    // 树编码只用低 29 位。缓存借高三位记录水色，写入 Field 时清除。
    tree_and_tone: u32,
}

impl PackedCell {
    pub(super) const EMPTY: Self = Self {
        ground: [0; 2],
        color: [0; 4],
        bed: [0; 4],
        tree_and_tone: 0,
    };

    pub(super) fn new(cell: Cell) -> Self {
        let [r, g, b] = cell.color;
        let tree = cell.tree.map_or(0, |tree| tree.pack());
        let top = level_of(cell.top);
        match cell.water {
            Some(bed) => {
                let [br, bg, bb] = bed.color;
                let tone = u32::from(bed.tone & 3) + 1;
                Self {
                    ground: [level_of(cell.top - f32::from(bed.depth)), top],
                    color: [r, g, b, 0],
                    bed: [br, bg, bb, bed.depth],
                    tree_and_tone: tree | (tone << TREE_BITS),
                }
            }
            None => Self {
                ground: [top, 0],
                color: [r, g, b, 255],
                bed: [0; 4],
                tree_and_tone: tree,
            },
        }
    }

    pub(super) fn tree(&self) -> u32 {
        self.tree_and_tone & TREE_MASK
    }

    // 0 表示陆地，1 到 4 对应原水色 0 到 3。
    pub(super) fn tone(&self) -> u8 {
        (self.tree_and_tone >> TREE_BITS) as u8
    }
}
