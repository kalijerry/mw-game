//! 核对分区边界、位序和灯的最大贡献范围。
use super::*;

fn lamp(at: Vec3, reach: f32) -> Entry {
    Entry {
        at: at.extend(reach).to_array(),
        color: [0.25, 0.5, 1., 0.125],
        side: [0., 0., 1., 2056.],
    }
}

fn lookup(table: &Table, world: Vec3) -> Option<u64> {
    let cell = ((world - Vec3::from_slice(&table.start)) / EDGE).floor();
    if table.start[3] == 0. || cell.min_element() < 0. || cell.max_element() >= SIDE as f32 {
        return None;
    }
    Some(
        table.axis(0, cell.x as usize)
            & table.axis(1, cell.y as usize)
            & table.axis(2, cell.z as usize),
    )
}

#[test]
fn packed_words_keep_original_slots_and_respect_cell_bounds() {
    let mut lamps = [lamp(Vec3::splat(32.), 1.); MORE];
    for i in [0, 31, 32, 55] {
        lamps[i] = lamp(Vec3::splat(-0.5), 1.);
    }
    let table = Table::build(Vec3::splat(-0.25), &lamps);
    assert_eq!(table.start, [-72., -72., -72., 56.]);
    let slots = (1_u64 << 0) | (1_u64 << 31) | (1_u64 << 32) | (1_u64 << 55);
    assert_eq!(lookup(&table, Vec3::splat(-0.5)), Some(slots));
    assert_eq!(lookup(&table, Vec3::splat(-72.)), Some(0));
    assert_eq!(lookup(&table, Vec3::splat(-72.001)), None);
    assert_eq!(lookup(&table, Vec3::splat(56.)), None);
}

#[test]
fn indexed_cells_keep_direct_and_manhattan_reach() {
    let eye = Vec3::new(-6100.25, 9700.125, 6123.75);
    let lamps: [Entry; MORE] = std::array::from_fn(|i| {
        let off = i as f32 - 28.;
        lamp(
            eye + Vec3::new(off, off * -0.625, off * 0.35),
            1. + (i % 15) as f32,
        )
    });
    let table = Table::build(eye, &lamps);
    let start = Vec3::from_slice(&table.start);
    for x in 0..SIDE {
        for y in 0..SIDE {
            for z in 0..SIDE {
                // 每格都取贴近格子一角的点，包含正负渲染坐标及跨边界的灯。
                let world = start
                    + EDGE * Vec3::new(x as f32, y as f32, z as f32)
                    + Vec3::new(0.001, 7.999, 4.);
                let mask = lookup(&table, world).unwrap();
                for (slot, lamp) in lamps.iter().enumerate() {
                    let delta = (Vec3::from_slice(&lamp.at) - world).abs();
                    let reach = lamp.at[3];
                    // 灯板只在原中心的欧氏截止距离内移动光心；方块光假设最宽的 block=0。
                    if delta.length() <= reach + 1. || (reach - delta.element_sum()) / 15. >= -0.4 {
                        assert_ne!(
                            mask & (1_u64 << slot),
                            0,
                            "missing slot {slot} at {world:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn disabled_and_dense_cells_use_full_list_in_statistics() {
    let lamps = [lamp(Vec3::ZERO, 14.); 8];
    let disabled = Table::build(Vec3::ZERO, &lamps[..7]);
    assert_eq!(lookup(&disabled, Vec3::ZERO), None);
    assert_eq!(disabled.candidate_stats(7), (7., 0));
    assert_eq!(Table::build(Vec3::splat(SAFE_COORD), &lamps).start[3], 0.);

    let dense = Table::build(Vec3::ZERO, &lamps);
    // 半径 20 格，每轴的六个格子都保留八盏灯。
    assert_eq!(dense.candidate_stats(8), (8. * 216. / 4096., 216));
    let split = [lamps, [lamp(Vec3::splat(48.), 14.); 8]].concat();
    let sparse = Table::build(Vec3::ZERO, &split);
    assert_eq!(sparse.candidate_stats(16).1, 0);
}
