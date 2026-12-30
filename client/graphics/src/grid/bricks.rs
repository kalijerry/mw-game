//! 每个区块的 2×2×2 占用掩码，接在原格数据的尾部供倒影步进使用。
use super::{occupied, slot, VoxelGrid, CELLS, CELL_BYTES, LAMP_ONLY, SLOTS};
use wgpu::{Device, Queue};

const WORDS: usize = 8 * 8 * 8 / u32::BITS as usize;
const FIRST_WORD: usize = SLOTS as usize * CELLS;
pub(super) const BYTES: u64 = SLOTS * (WORDS * size_of::<u32>()) as u64;

type Mask = [u32; WORDS];

pub(super) struct BrickMasks {
    sent: Vec<Mask>,
}

pub(crate) fn sparse_bricks_enabled(device: &Device) -> bool {
    static REQUESTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let total = SLOTS * CELL_BYTES + BYTES;
    let limits = device.limits();
    *REQUESTED.get_or_init(|| std::env::var_os("MW_SPARSE_BRICKS").is_some_and(|v| v == "1"))
        && total <= limits.max_storage_buffer_binding_size.into()
        && total <= limits.max_buffer_size
}

impl BrickMasks {
    pub(super) fn for_device(device: &Device) -> Option<Self> {
        sparse_bricks_enabled(device).then(|| Self {
            sent: vec![[0; WORDS]; SLOTS as usize],
        })
    }

    /// 和格数据一起排入队列。换槽或卸载只改槽位记录，物理缓冲里的掩码保持原样。
    pub(super) fn update(
        &mut self,
        at: usize,
        cells: &[u32; CELLS],
        send: impl FnOnce(usize, &[u32]),
    ) {
        let next = mask(cells);
        if self.sent[at] != next {
            send(FIRST_WORD + at * WORDS, &next);
            self.sent[at] = next;
        }
    }
}

impl VoxelGrid {
    pub(super) fn upload_bricks(&mut self, queue: &Queue, chunk: [i32; 3], cells: &[u32; CELLS]) {
        if let Some(bricks) = &mut self.bricks {
            bricks.update(slot(chunk) as usize, cells, |first, words| {
                queue.write_buffer(
                    &self.cells,
                    (first * size_of::<u32>()) as u64,
                    bytemuck::cast_slice(words),
                );
            });
        }
    }
}

fn mask(cells: &[u32; CELLS]) -> Mask {
    let mut mask = [0; WORDS];
    let mut flagged_air = 0u64;
    let mut occupied_coarse = 0u64;
    for (i, &cell) in cells.iter().enumerate() {
        let solid = occupied(cell);
        if solid || cell & LAMP_ONLY != 0 {
            let (x, z, y) = (i % 16, i / 16 % 16, i / 256);
            let coarse = x / 4 + z / 4 * 4 + y / 4 * 16;
            let fine = (x / 2 % 2) + (z / 2 % 2) * 2 + (y / 2 % 2) * 4;
            mask[coarse / 4] |= 1 << (coarse % 4 * 8 + fine);
            if solid {
                occupied_coarse |= 1 << coarse;
            } else {
                flagged_air |= 1 << coarse;
            }
        }
    }
    // 原粗掩码只认材质编号。无材质的形状标记只在原步进会访问的粗块里保留。
    let mut clear = flagged_air & !occupied_coarse;
    while clear != 0 {
        let coarse = clear.trailing_zeros() as usize;
        mask[coarse / 4] &= !(255 << (coarse % 4 * 8));
        clear &= clear - 1;
    }
    mask
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{cell, LEAFY, SHAPED, WATER};

    #[test]
    fn every_cell_marks_its_aligned_brick() {
        let mut cells = [0; CELLS];
        for i in 0..CELLS {
            let (x, y, z) = (i & 15, i >> 8, (i >> 4) & 15);
            let mut expected = [0; WORDS];
            let bit = (x & 12) * 2 + (y & 2) * 2 + (z & 2) + (x & 2) / 2;
            expected[y / 4 * 4 + z / 4] = 1 << bit;
            cells[i] = cell(1, 0, 0) | SHAPED;
            assert_eq!(mask(&cells), expected, "格子 {x},{y},{z}");
            cells[i] = 0;
        }
    }

    #[test]
    fn flagged_air_preserves_the_original_coarse_skip() {
        let mut cells = [0; CELLS];
        cells[2] = SHAPED;
        cells[6] = LAMP_ONLY;
        assert_eq!(mask(&cells), [0; WORDS]);

        cells[0] = cell(1, 0, 0);
        assert_eq!(mask(&cells)[0], 0b11);
    }

    #[test]
    fn reused_slot_updates_only_when_brick_occupancy_changes() {
        let mut cells = [cell(0, 15, 0) | WATER; CELLS];
        let mut masks = BrickMasks {
            sent: vec![[0; WORDS]; 2],
        };
        masks.update(1, &cells, |_, _| panic!("只有水和光"));
        cells[0] = cell(1, 0, 0) | LEAFY;
        masks.update(1, &cells, |first, words| {
            assert_eq!(first, FIRST_WORD + WORDS);
            assert_eq!(words[0], 1);
        });
        cells[0] = cell(1, 3, 5) | SHAPED;
        masks.update(1, &cells, |_, _| panic!("细砖没有变化"));
        cells[0] = 0;
        cells[CELLS - 1] = cell(2, 0, 0) | LAMP_ONLY;
        masks.update(1, &cells, |_, words| {
            assert_eq!(words[0], 0);
            assert_eq!(words[WORDS - 1], 1 << 31);
        });
        cells[CELLS - 1] = 0;
        masks.update(1, &cells, |_, words| assert_eq!(words, [0; WORDS]));
    }
}
