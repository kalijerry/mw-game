//! 保守标记倒影射线可能碰到的 2×2×2 细砖。每槽位只占 64 字节。
use super::{bricks, occupied, upload::changed_span, CELLS, CELL_BYTES, SHAPED, SLOTS};
use std::{ffi::OsStr, sync::OnceLock};
use wgpu::{Device, Limits};

const WORDS: usize = 16;
#[cfg(test)]
const FIRST_WORD: usize = ((SLOTS * CELL_BYTES + bricks::BYTES) / 4) as usize;
pub(super) const BYTES: u64 = SLOTS * WORDS as u64 * 4;

type Mask = [u32; WORDS];

pub(super) struct ReflectionBricks {
    first: usize,
    sent: Vec<Mask>,
}

pub(crate) fn reflection_bricks_enabled(device: &Device) -> bool {
    static REQUESTED: OnceLock<bool> = OnceLock::new();
    let requested = *REQUESTED.get_or_init(|| {
        std::env::var_os("MW_REFLECTION_BRICKS").as_deref() == Some(OsStr::new("1"))
    });
    allowed(
        requested,
        bricks::sparse_bricks_enabled(device),
        &device.limits(),
    )
}

fn allowed(requested: bool, sparse: bool, limits: &Limits) -> bool {
    let total = SLOTS * CELL_BYTES + bricks::BYTES + BYTES;
    requested
        && sparse
        && total <= limits.max_storage_buffer_binding_size
        && total <= limits.max_buffer_size
}

impl ReflectionBricks {
    pub(super) fn for_device(device: &Device, slots: usize) -> Option<Self> {
        reflection_bricks_enabled(device).then(|| Self {
            first: slots * (CELLS + (bricks::BYTES / SLOTS / 4) as usize),
            sent: vec![[0; WORDS]; slots],
        })
    }

    pub(super) fn update(
        &mut self,
        at: usize,
        cells: &[u32; CELLS],
        send: impl FnOnce(usize, &[u32]),
    ) {
        let next = mask(cells);
        let sent = &mut self.sent[at];
        if let Some(diff) = changed_span(sent, &next) {
            send(self.first + at * WORDS + diff.start, &next[diff.clone()]);
            sent[diff.clone()].copy_from_slice(&next[diff]);
        }
    }
}

fn can_hit(cell: u32) -> bool {
    // 倒影也会查发光体、小盒灯和透空贴图。有形状标志但没有材质的格也保守保留。
    cell & (0xffff | SHAPED) != 0
}

pub(super) fn occupancy_changed(old: &[u32], new: &[u32]) -> bool {
    old.iter()
        .zip(new)
        .any(|(&a, &b)| occupied(a) != occupied(b) || can_hit(a) != can_hit(b))
}

fn mask(cells: &[u32; CELLS]) -> Mask {
    let mut mask = [0; WORDS];
    let mut material_coarse = 0u64;
    let mut shape_coarse = 0u64;
    for (i, &cell) in cells.iter().enumerate().filter(|(_, &cell)| can_hit(cell)) {
        let (x, z, y) = (i & 15, (i >> 4) & 15, i >> 8);
        let coarse = x / 4 + z / 4 * 4 + y / 4 * 16;
        let fine = (x >> 1 & 1) + (z >> 1 & 1) * 2 + (y >> 1 & 1) * 4;
        mask[coarse / 4] |= 1 << (coarse % 4 * 8 + fine);
        if occupied(cell) {
            material_coarse |= 1 << coarse;
        } else {
            shape_coarse |= 1 << coarse;
        }
    }
    // 粗块判空沿用 summary：只有材质能让整个 4³ 小块进入逐格查询。
    let mut shape_only = shape_coarse & !material_coarse;
    while shape_only != 0 {
        let coarse = shape_only.trailing_zeros() as usize;
        mask[coarse / 4] &= !(255 << (coarse % 4 * 8));
        shape_only &= shape_only - 1;
    }
    mask
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{cell, links, summary, LAMP_ONLY, LEAFY, SPRIG, WATER};

    #[test]
    fn requires_opt_in_and_capacity_after_lighting_bricks() {
        let total = FIRST_WORD as u64 * 4 + BYTES;
        let mut limits = Limits {
            max_storage_buffer_binding_size: total,
            max_buffer_size: total,
            ..Limits::default()
        };
        assert!(allowed(true, true, &limits));
        assert!(!allowed(false, true, &limits));
        assert!(!allowed(true, false, &limits));
        limits.max_storage_buffer_binding_size -= 1;
        assert!(!allowed(true, true, &limits));
        limits.max_storage_buffer_binding_size = total;
        limits.max_buffer_size -= 1;
        assert!(!allowed(true, true, &limits));
    }

    #[test]
    fn each_fine_brick_has_an_independent_occupancy_bit() {
        let mut cells = [0; CELLS];
        for (offset, value) in [
            (0, cell(1, 0, 0)),
            (2, LAMP_ONLY),
            (32, LEAFY),
            (512, SHAPED),
        ] {
            cells[offset] = value;
        }
        cells[4] = SHAPED;
        cells[CELLS - 1] = cell(2, 0, 0) | SHAPED | links(63);
        cells[3 + 12 * 16 + 9 * 256] = cell(0, 15, 15) | WATER | SPRIG;
        let mut expected = [0; WORDS];
        expected[0] = 0b0001_0111;
        expected[WORDS - 1] = 1 << 31;
        assert_eq!(mask(&cells), expected);
    }

    #[test]
    fn packed_coarse_bytes_match_the_existing_material_summary() {
        let mut cells = [0; CELLS];
        for coarse in 0..64 {
            let (x, z, y) = (coarse % 4 * 4, coarse / 4 % 4 * 4, coarse / 16 * 4);
            let first = x + z * 16 + y * 256;
            cells[first] = SHAPED;
            if coarse % 3 == 1 || coarse == 63 {
                cells[first + 2] = cell(1, 0, 0);
            }
        }
        let bytes = mask(&cells).map(u32::to_le_bytes);
        let active = bytes
            .as_flattened()
            .iter()
            .enumerate()
            .fold(0u64, |bits, (i, &byte)| bits | (u64::from(byte != 0) << i));
        assert_eq!(active, summary(&cells).1);
    }

    #[test]
    fn changing_last_material_updates_the_coarse_byte_even_if_shape_remains() {
        let mut masks = ReflectionBricks {
            first: FIRST_WORD,
            sent: vec![[0; WORDS]],
        };
        let mut cells = [0; CELLS];
        cells[0] = SHAPED;
        let solid = cell(1, 0, 0);
        assert!(occupancy_changed(&[SHAPED], &[solid]));
        assert!(occupancy_changed(&[solid], &[SHAPED]));
        cells[2] = solid;
        masks.update(0, &cells, |_, words| assert_eq!(words, [3]));
        cells[2] = SHAPED;
        masks.update(0, &cells, |_, words| assert_eq!(words, [0]));
    }

    #[test]
    fn reused_slot_clears_stale_bricks_without_reuploading_unchanged_words() {
        let mut masks = ReflectionBricks {
            first: FIRST_WORD,
            sent: vec![[0; WORDS]; 2],
        };
        let mut cells = [0; CELLS];
        cells[2] = cell(1, 0, 0) | LAMP_ONLY;
        cells[CELLS - 1] = cell(2, 0, 0);
        masks.update(1, &cells, |first, words| {
            assert_eq!(first, FIRST_WORD + WORDS);
            assert_eq!(words[0], 2);
            assert_eq!(words[WORDS - 1], 1 << 31);
        });
        let lit = cell(7, 15, 15) | SHAPED | links(63);
        assert!(!occupancy_changed(&cells[2..3], &[lit]));
        assert!(occupancy_changed(&cells[2..3], &[cell(0, 15, 15)]));
        cells[2] = 0;
        masks.update(1, &cells, |first, words| {
            assert_eq!(first, FIRST_WORD + WORDS);
            assert_eq!(words, [0]);
        });
    }
}
