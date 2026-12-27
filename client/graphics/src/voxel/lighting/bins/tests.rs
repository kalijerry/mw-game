//! 对照先写全部粗格、再覆盖密格的旧布局。只共享未修改的单格评分。
use super::*;
use std::cell::Cell as Counter;

thread_local! {
    static WORK: Counter<(usize, usize)> = const { Counter::new((0, 0)) };
}

pub(super) fn record(mask: u128) {
    let (calls, visits) = WORK.get();
    WORK.set((calls + 1, visits + mask.count_ones() as usize));
}

fn reference(table: &mut Table, start: Vec3, masks: &[u128]) {
    let mut dense = Vec::new();
    for (i, &mask) in masks.iter().enumerate() {
        if mask == 0 {
            continue;
        }
        if mask.count_ones() > 8 {
            dense.push(i);
        }
        let centre = start + (coords(i, 8) + Vec3::splat(0.5)) * 16.;
        let ids = table.nearest(centre, 8., mask);
        let j = 2 * (i % 2);
        table.cells[i / 2][j..j + 2].copy_from_slice(&ids);
    }
    dense.sort_by_key(|&i| std::cmp::Reverse(masks[i].count_ones()));
    let mut next = 0;
    for (rank, &i) in dense.iter().enumerate() {
        if next == 256 {
            break;
        }
        let side: usize = if next + 64 + 8 * (dense.len() - rank - 1) <= 256 {
            4
        } else {
            2
        };
        let j = 2 * (i % 2);
        table.cells[i / 2][j] = 255 | ((side as u32) << 8);
        table.cells[i / 2][j + 1] = (512 + next) as u32;
        let corner = start + coords(i, 8) * 16.;
        let width = 16. / side as f32;
        for sub in 0..side.pow(3) {
            let centre = corner + (coords(sub, side) + Vec3::splat(0.5)) * width;
            let ids = table.nearest(centre, width * 0.5, masks[i]);
            let k = 2 * (next % 2);
            table.fine[next / 2][k..k + 2].copy_from_slice(&ids);
            next += 1;
        }
    }
}

#[test]
fn same_upload_and_only_final_lists_scored() {
    let start = Vec3::splat(-64.);
    for (count, radius, old, new) in [
        (1, 4., 8, 8),
        (8, 4., 8, 8),
        // 八个密格分到三个 4³ 和五个 2³ 子表。
        (9, 4., 8 + 232, 232),
        // 半径上界落在格面，粗筛包含两端，5³ 个密格中前 32 个细分。
        (128, 32., 125 + 256, 93 + 256),
    ] {
        let mut builder = Builder::new(Vec3::ZERO);
        let mut expected = Table::zeroed();
        for id in (0..count).rev() {
            let lamp = Entry {
                at: [0., 0., 0., radius],
                power: [1.; 4],
                axis: if id % 3 == 0 {
                    [0., 1., 0., 0.8]
                } else {
                    [0., 0., 0., -1.]
                },
            };
            expected.sources[id] = lamp;
            builder.offer(lamp, id as u64);
        }
        WORK.set((0, 0));
        let (header, actual) = builder.finish().unwrap();
        assert_eq!(header, [-64., -64., -64., count as f32]);
        assert_eq!(WORK.replace((0, 0)), (new, new * count));

        let mut masks = [0; 512];
        let span = if radius == 4. { 3..=4 } else { 2..=6 };
        for z in span.clone() {
            for y in span.clone() {
                for x in span.clone() {
                    masks[x + 8 * y + 64 * z] = u128::MAX >> (128 - count);
                }
            }
        }
        reference(&mut expected, start, &masks);
        assert_eq!(WORK.replace((0, 0)), (old, old * count));
        assert!(bytemuck::bytes_of(&actual) == bytemuck::bytes_of(&expected));
        let first = if count == 9 { 255 } else { 1 };
        assert_eq!(actual.cells[292 / 2][0] & 255, first);
    }
}

#[test]
fn mixed_density_keeps_sparse_ids_and_prioritizes_more_candidates() {
    let mut masks = [0; 512];
    masks[..6].copy_from_slice(&[511, 0, 255, 511, 511, 1023]);
    masks[6] = 511;
    let mut actual = Table::zeroed();
    for lamp in &mut actual.sources[..10] {
        lamp.at = [48., 8., 8., 32.];
        lamp.power = [1.; 4];
        lamp.axis[3] = -1.;
    }
    let mut expected = actual;
    WORK.set((0, 0));
    reference(&mut expected, Vec3::ZERO, &masks);
    let (calls, visits) = WORK.replace((0, 0));
    actual.divide(Vec3::ZERO, &masks);
    assert_eq!(WORK.replace((0, 0)), (calls - 5, visits - 46));
    assert!(bytemuck::bytes_of(&actual) == bytemuck::bytes_of(&expected));
    assert_eq!(actual.cells[1][..2], [0x04030201, 0x08070605]);
    assert_eq!(actual.cells[2][3], 512);
}
