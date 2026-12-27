//! 摆法和条件：管道长短、厚靶散热、束流、电网档位、出料口。

use super::*;
use mw_decay::{PER_ITEM, UNIT};

/// 同样六块薄靶，稳定岛核素一共攒了多少毫份，没凑够整件的也算。
fn yield_of(gap: i32, tube: &str) -> u64 {
    let mut hot = Hot::row(gap, tube);
    hot.stock("heavy_target_thin", 6);
    hot.run(200_000, 1_000);
    let rest = hot.read(hot.fixer).cell.island;
    u64::from(hot.island()) * PER_ITEM * UNIT + rest
}

#[test]
fn a_long_way_to_the_fixer_costs_product_and_fast_tubes_win_some_back() {
    let near = yield_of(1, "transfer_tube");
    let far = yield_of(20, "transfer_tube");
    let fast = yield_of(20, "transfer_tube_t7");
    assert!(
        near > fast && fast > far,
        "近 {near}，远但快 {fast}，远 {far}"
    );
}

#[test]
fn a_thick_target_wants_ten_coolers_around_it() {
    // 束流、管道和电缆那一层中间留着，冷却块放在下面一层，再加前面一格。
    let below = (0..9).map(|i| [i / 3 - 1, -1, i % 3 - 1]);
    let spots: Vec<_> = below.chain([[0, 0, -1]]).collect();
    let shoot = |coolers: usize| {
        let mut hot = Hot::row(1, "transfer_tube");
        for &at in &spots[..coolers] {
            hot.put(TARGET.offset(at), "target_cooler");
        }
        hot.flush();
        hot.stock("heavy_target_thick", 2);
        hot.run(90_000, 1_000);
        assert_eq!(usize::from(hot.read(TARGET).coolers), coolers);
        (hot.island(), hot.state.hot_line.take_milestones().thick)
    };
    let (bare, short, full) = (shoot(0), shoot(9), shoot(10));
    assert_eq!(bare, short, "差一块也按减半算");
    assert_eq!((bare.1, full.1), (0, 2));
    assert!(full.0 > bare.0, "够 {full:?}，不够 {bare:?}");
}

#[test]
fn a_cut_beam_or_a_weak_grid_stops_the_target() {
    let mut hot = Hot::row(1, "transfer_tube");
    hot.stock("heavy_target_thin", 2);
    let cut = TARGET.offset([0, 0, 1]);
    hot.put(cut, "plant_wall");
    hot.flush();
    hot.run(30_000, 1_000);
    assert_eq!(hot.read(TARGET).wait, Some(HotWait::Beam));
    assert_eq!(hot.made(TARGET, "heavy_target_spent"), 0);

    hot.put(cut, "beam_cavity");
    hot.flush();
    hot.power(5, 5_000);
    hot.run(30_000, 1_000);
    assert_eq!(hot.read(TARGET).wait, Some(HotWait::Power));

    hot.power(6, 5_000);
    hot.run(30_000, 1_000);
    assert!(hot.made(TARGET, "heavy_target_spent") > 0);
}

#[test]
fn a_full_tray_stops_new_shots_until_it_is_emptied() {
    let mut hot = Hot::row(1, "transfer_tube");
    let spent = hot.state.industry.items().id("heavy_target_spent").unwrap();
    let room = hot.machine(TARGET, |m| m.output.insert(spent.0, 1_000));
    assert!(room > 0);
    hot.stock("heavy_target_thin", 3);
    hot.run(60_000, 1_000);
    assert_eq!(hot.read(TARGET).wait, Some(HotWait::OutputFull));
    assert_eq!(hot.read(TARGET).cell.made, 1, "欠着货就不再开新的一块");
    hot.machine(TARGET, |m| m.output.extract(spent.0, room));
    hot.run(60_000, 1_000);
    assert_eq!(hot.read(TARGET).cell.made, 3);
}
