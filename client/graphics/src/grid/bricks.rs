//! 每格两位的灯光遮挡记录，按 2×2×2 细砖排在格数据尾部。
use super::{
    upload::changed_span, Material, CELLS, CELL_BYTES, LAMP_ONLY, LEAFY, MATERIALS, SHAPED, SLOTS,
};
use std::ffi::{OsStr, OsString};
use std::sync::OnceLock;
use wgpu::{Device, Limits};

const WORDS: usize = CELLS * 2 / u32::BITS as usize;
#[cfg(test)]
const FIRST_WORD: usize = SLOTS as usize * CELLS;
pub(super) const BYTES: u64 = SLOTS * (WORDS * size_of::<u32>()) as u64;

type Mask = [u32; WORDS];

pub(super) struct BrickMasks {
    first: usize,
    sent: Vec<Mask>,
}

pub(crate) fn sparse_bricks_enabled(device: &Device) -> bool {
    // 同一进程内，着色器和网格缓冲沿用首次读取的开关。
    static SETTING: OnceLock<Option<OsString>> = OnceLock::new();
    let value = SETTING.get_or_init(|| std::env::var_os("MW_SPARSE_BRICKS"));
    sparse_bricks_allowed(value.as_deref(), &device.limits())
}

fn sparse_bricks_allowed(value: Option<&OsStr>, limits: &Limits) -> bool {
    let total = SLOTS * CELL_BYTES + BYTES;
    value != Some(OsStr::new("0"))
        && total <= limits.max_storage_buffer_binding_size
        && total <= limits.max_buffer_size
}

impl BrickMasks {
    pub(super) fn for_device(device: &Device, slots: usize) -> Option<Self> {
        sparse_bricks_enabled(device).then(|| Self {
            first: slots * CELLS,
            sent: vec![[0; WORDS]; slots],
        })
    }

    /// 和格数据一起排入队列。换槽或卸载只改槽位记录。
    pub(super) fn update(
        &mut self,
        at: usize,
        cells: &[u32; CELLS],
        materials: &[Material],
        send: impl FnOnce(usize, &[u32]),
    ) {
        let next = mask(cells, materials);
        let sent = &mut self.sent[at];
        if let Some(diff) = changed_span(sent, &next) {
            send(self.first + at * WORDS + diff.start, &next[diff.clone()]);
            sent[diff.clone()].copy_from_slice(&next[diff]);
        }
    }
}

fn emissive(material: &Material) -> bool {
    material.emission != 0
}

pub(super) fn emission_changed(old: &[Material], new: &[Material]) -> bool {
    // 材质 0 始终表示空气，超过材质缓冲容量的条目不能被格数据引用。
    let old = old.get(1..old.len().min(MATERIALS)).unwrap_or_default();
    let new = new.get(1..new.len().min(MATERIALS)).unwrap_or_default();
    let shared = old.len().min(new.len());
    old[..shared]
        .iter()
        .zip(&new[..shared])
        .any(|(old, new)| emissive(old) != emissive(new))
        || old[shared..].iter().chain(&new[shared..]).any(emissive)
}

fn mask(cells: &[u32; CELLS], materials: &[Material]) -> Mask {
    let mut mask = [0; WORDS];
    for (i, &cell) in cells.iter().enumerate() {
        let shape = cell & SHAPED;
        let material = (cell & 0xffff) as usize;
        let kind = if shape == SHAPED {
            2
        } else if material == 0
            || shape == LAMP_ONLY
            || materials.get(material).is_some_and(emissive)
        {
            continue;
        } else if shape == LEAFY {
            2
        } else {
            1
        };
        let (x, y, z) = (i & 15, i >> 8, (i >> 4) & 15);
        let word = x / 4 + z / 2 * 4 + y / 2 * 32;
        let shift = ((x & 2) * 4 + (z & 1) * 2 + (y & 1) * 4 + (x & 1)) * 2;
        mask[word] |= kind << shift;
    }
    mask
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::cell;

    #[test]
    fn sparse_bricks_default_on_and_allow_explicit_opt_out() {
        let limits = Limits::default();
        assert!(sparse_bricks_allowed(None, &limits));
        assert!(!sparse_bricks_allowed(Some(OsStr::new("0")), &limits));
        assert!(sparse_bricks_allowed(Some(OsStr::new("1")), &limits));
    }

    #[test]
    fn sparse_bricks_require_capacity_for_the_entire_grid_buffer() {
        let total = SLOTS * CELL_BYTES + BYTES;
        let mut limits = Limits {
            max_storage_buffer_binding_size: total,
            max_buffer_size: total,
            ..Limits::default()
        };
        assert!(sparse_bricks_allowed(None, &limits));

        limits.max_storage_buffer_binding_size = total - 1;
        assert!(!sparse_bricks_allowed(None, &limits));

        limits.max_storage_buffer_binding_size = total;
        limits.max_buffer_size = total - 1;
        assert!(!sparse_bricks_allowed(None, &limits));
        assert!(!sparse_bricks_allowed(Some(OsStr::new("1")), &limits));
    }

    #[test]
    fn every_cell_marks_its_aligned_brick() {
        let mut cells = [0; CELLS];
        for i in 0..CELLS {
            let (x, y, z) = (i & 15, i >> 8, (i >> 4) & 15);
            let fine = [x, z, y].map(|n| n / 2);
            let index = fine[0] + fine[1] * 8 + fine[2] * 64;
            let corner = (x % 2) + (z % 2) * 2 + (y % 2) * 4;
            let mut expected = [0; WORDS];
            expected[index / 2] = 2 << ((index % 2 * 8 + corner) * 2);
            cells[i] = cell(1, 0, 0) | SHAPED;
            assert_eq!(mask(&cells, &[]), expected, "格子 {x},{y},{z}");
            cells[i] = 0;
        }
    }

    #[test]
    fn lights_and_air_are_passable_but_shapes_and_leaves_need_geometry() {
        let mut cells = [0; CELLS];
        let materials = [
            Material::default(),
            Material {
                emission: 1,
                ..Material::default()
            },
        ];
        cells[0] = cell(1, 0, 0);
        cells[1] = cell(2, 0, 0) | LAMP_ONLY;
        cells[2] = cell(2, 0, 0);
        cells[3] = cell(1, 0, 0) | SHAPED;
        cells[16] = cell(2, 0, 0) | LEAFY;
        assert_eq!(mask(&cells, &materials)[0], 1 << 16 | 2 << 18 | 2 << 4);
    }

    #[test]
    fn only_addressable_emission_transitions_invalidate_masks() {
        let dark = Material::default();
        let lit = Material {
            emission: 1,
            ..dark
        };
        let brighter = Material {
            emission: 255,
            ..dark
        };
        assert!(!emission_changed(&[], &[lit, dark]));
        assert!(!emission_changed(&[dark, lit], &[dark, brighter]));
        assert!(emission_changed(&[], &[dark, lit]));
        assert!(emission_changed(&[dark, lit], &[dark]));
        assert!(emission_changed(&[dark, dark], &[dark, lit]));

        let mut materials = vec![dark; MATERIALS];
        materials[MATERIALS - 1] = lit;
        assert!(emission_changed(&[], &materials));
        materials[MATERIALS - 1] = dark;
        materials.push(lit);
        assert!(!emission_changed(&[], &materials));
    }

    #[test]
    fn changing_emission_refreshes_a_physical_slot_without_cell_edits() {
        let mut cells = [0; CELLS];
        cells[0] = cell(1, 0, 0);
        let dark = Material::default();
        let lit = Material {
            emission: 1,
            ..dark
        };
        let mut masks = BrickMasks {
            first: FIRST_WORD,
            sent: vec![[0; WORDS]],
        };
        let mut writes = Vec::new();
        for table in [&[dark, dark][..], &[dark, lit][..], &[][..]] {
            masks.update(0, &cells, table, |_, words| writes.extend_from_slice(words));
        }
        assert_eq!(writes, [1, 0, 1]);
    }

    #[test]
    fn reused_slot_sends_only_changed_words() {
        let mut cells = [cell(0, 15, 0); CELLS];
        let mut masks = BrickMasks {
            first: FIRST_WORD,
            sent: vec![[0; WORDS]; 2],
        };
        masks.update(1, &cells, &[], |_, _| panic!("只有光"));
        cells[0] = cell(1, 0, 0) | LEAFY;
        masks.update(1, &cells, &[], |first, words| {
            assert_eq!(first, FIRST_WORD + WORDS);
            assert_eq!(words, [2]);
        });
        cells[0] = cell(1, 3, 5) | SHAPED;
        masks.update(1, &cells, &[], |_, _| panic!("遮挡类型没有变化"));
        cells[CELLS - 1] = cell(2, 0, 0);
        masks.update(1, &cells, &[], |first, words| {
            assert_eq!(first, FIRST_WORD + WORDS * 2 - 1);
            assert_eq!(words, [1 << 30]);
        });
    }
}
