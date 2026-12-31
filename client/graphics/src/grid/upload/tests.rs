//! 校验上传区间与写后内容，无需图形设备。
use super::*;
use crate::grid::{cell, links, slot, SHAPED, WATER};

#[test]
fn changed_span_is_exact_even_beyond_the_last_full_group() {
    let mut before = [0u32; 137];
    let mut after = before;
    assert_eq!(changed_span::<u32>(&[], &[]), None);
    assert_eq!(changed_span(&before, &after), None);
    for at in [0, 63, 64, 127, 128, 136] {
        after[at] = 1;
        assert_eq!(changed_span(&before, &after), Some(at..at + 1));
        before[at] = 1;
    }
    after[63] = 2;
    after[136] = 2;
    assert_eq!(changed_span(&before, &after), Some(63..137));
}

#[test]
fn cell_writes_preserve_flags_and_use_the_physical_slot_after_wrap() {
    let from = slot([-1, 0, 0]) as usize;
    assert_eq!(from, slot([15, 0, 0]) as usize);
    let mut shadow = CellShadow::default();
    let mut gpu = Box::new([0; CELLS]);
    let mut writes = Vec::new();
    let mut send = |first: usize, _: &[u32], values: &[u32], _: bool| {
        let offset = first - from * CELLS;
        gpu[offset..offset + values.len()].copy_from_slice(values);
        writes.push((offset * 4, values.to_vec()));
    };
    let mut cells = [0; CELLS];
    cells[30] = cell(64123, 12, 13) | SHAPED | links(63);
    cells[31] = cell(0, 2, 14) | WATER;
    assert!(shadow.write(from, &cells, &mut send));
    assert!(!shadow.write(from, &cells, &mut send));
    cells[31] ^= 1 << 16;
    assert!(!shadow.write(from, &cells, &mut send));
    // 槽位换成全空新区块，必须覆盖前一个区块留下的字。
    cells.fill(0);
    assert!(shadow.write(from, &cells, &mut send));
    assert_eq!(*gpu, cells);
    let shaped = cell(64123, 12, 13) | SHAPED | links(63);
    let water = cell(0, 2, 14) | WATER;
    assert_eq!(
        writes,
        [
            (30 * 4, vec![shaped, water]),
            (31 * 4, vec![water ^ (1 << 16)]),
            (30 * 4, vec![0, 0])
        ]
    );
}

#[test]
fn sparse_masks_only_refresh_for_material_and_shape_changes() {
    let mut shadow = CellShadow::default();
    let mut cells = [0; CELLS];
    let mut refreshes = Vec::new();
    let mut send = |offset, old: &[u32], new: &[u32], material_changed| {
        if material_changed || cell_bits_changed(old, new, SHAPED) {
            refreshes.push(offset);
        }
    };

    cells[40] = cell(0, 10, 11) | WATER;
    assert!(!shadow.write(1, &cells, &mut send));
    cells[17] = SHAPED;
    assert!(!shadow.write(1, &cells, &mut send));
    cells[17] |= links(1);
    assert!(!shadow.write(1, &cells, &mut send));
    cells[40] = cell(1, 10, 11);
    assert!(shadow.write(1, &cells, &mut send));
    cells[40] ^= 1 << 16;
    assert!(!shadow.write(1, &cells, &mut send));
    cells.fill(0);
    assert!(shadow.write(1, &cells, &mut send));
    assert_eq!(refreshes, [CELLS + 17, CELLS + 40, CELLS + 17]);
}

#[test]
fn adjacent_slot_writes_merge_and_reverted_slots_are_skipped() {
    let mut slots = SlotUploads::default();
    let loaded = record([1, 0, 0], 7, 2, false);
    let waiting = record([0, 0, 0], 0, 0, true);
    slots.update(63, waiting);
    slots.update(64, loaded);
    slots.update(65, EMPTY);
    slots.update(65, [0; 8]);

    let mut writes = Vec::new();
    slots.flush(|start, values| writes.push((start, values.to_vec())));
    assert_eq!(writes, [(63 * 8 + 6, vec![1, 0, 1, 0, 0, 7, 2, 0, 0, 1])]);

    writes.clear();
    let mut unready = loaded;
    unready[7] = 0;
    slots.update(64, unready);
    slots.flush(|start, values| writes.push((start, values.to_vec())));
    slots.update(64, loaded);
    slots.flush(|start, values| writes.push((start, values.to_vec())));
    assert_eq!(writes, [(64 * 8 + 7, vec![0]), (64 * 8 + 7, vec![1])]);
    slots.flush(|_, _| panic!("未修改的记录不上传"));
}

#[test]
fn expanding_and_shrinking_materials_touch_the_changed_words() {
    let old = [[1, 2, 3, 4], [0, 0, 0, 0]];
    let new = [[1, 2, 3, 4], [0, 7, 0, 0]];
    let grow = changed_span(old.as_flattened(), new.as_flattened()).unwrap();
    let shrink = changed_span(new.as_flattened(), old.as_flattened()).unwrap();
    assert_eq!((&new.as_flattened()[grow.clone()], grow), (&[7][..], 5..6));
    assert_eq!(
        (&old.as_flattened()[shrink.clone()], shrink),
        (&[0][..], 5..6)
    );
}
