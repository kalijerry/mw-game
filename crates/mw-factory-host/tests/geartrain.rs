//! 齿轮传动接线端到端验收：水车经大小齿轮、转角齿轮和传动轴带动粉碎机出料，
//! 超载、挤齿、超速、打架与同串异速双面驱载都会使整串停转，拆回后恢复。

mod geartrain_kit;

use geartrain_kit::{build_base_train, Yard, HOME};
use mw_factory_host::Motion;
use mw_machine::GearFault;
use mw_world::BlockPos;

#[test]
fn waterwheel_drives_crusher_through_gears_and_stops_on_overload() {
    let mut y = Yard::new();
    let (wheel, large, c1) = build_base_train(&mut y);
    let (small, c2, c3) = (
        HOME.offset([1, 1, 2]),
        HOME.offset([2, 1, 1]),
        HOME.offset([2, 2, 1]),
    );
    assert_eq!(y.fault(wheel), None);
    assert_eq!(y.rpm(large), Some(16.0));
    assert_eq!(y.rpm(small), Some(-32.0));
    assert_eq!(y.rpm(c1), Some(-32.0));

    y.feed_ore(c1, 8);
    y.step_ms(4500, 50);
    assert!(y.dust(c1) >= 3 && y.state.motion(c1) == Motion::Run);

    // 加第 2 台粉碎机（32 RPM × 2 × 8 = 512 == 512），两台齐出料。
    y.put_all(&[
        ([2, 1, 2], "base:gear_small:z"),
        ([2, 1, 1], "base:crusher"),
    ]);
    y.feed_ore(c2, 8);
    let before1 = y.dust(c1);
    y.step_ms(4500, 50);
    assert_eq!(y.fault(wheel), None);
    assert!(y.dust(c1) > before1 && y.dust(c2) >= 3);

    // 再加第 3 台粉碎机（768 > 512），整串过载停转。
    y.put_all(&[
        ([2, 2, 2], "base:gear_small:z"),
        ([2, 2, 1], "base:crusher"),
    ]);
    y.feed_ore(c3, 8);
    for pos in [wheel, large, small, c1, c2, c3] {
        assert_eq!(y.fault(pos), Some(GearFault::Overload), "{pos:?}");
    }
    assert_eq!(y.rpm(large), Some(0.0));
    let snap = [y.dust(c1), y.dust(c2), y.dust(c3)];
    y.step_ms(5000, 50);
    assert_eq!([y.dust(c1), y.dust(c2), y.dust(c3)], snap);
    for pos in [c1, c2, c3] {
        assert_eq!(y.state.motion(pos), Motion::Unpowered, "{pos:?}");
    }

    // 拆掉第 3 台粉碎机后恢复。
    y.put(c3, "base:air");
    assert_eq!(y.fault(wheel), None);
    y.step_ms(4500, 50);
    assert!(y.dust(c1) > snap[0] && y.dust(c2) > snap[1]);
}

#[test]
fn two_waterwheels_share_capacity_and_drying_one_stops_all() {
    let mut y = Yard::new();
    let (w1, _large, c1) = build_base_train(&mut y);
    let (c2, c3) = (HOME.offset([2, 1, 1]), HOME.offset([2, 2, 1]));
    y.put_all(&[
        ([2, 1, 2], "base:gear_small:z"),
        ([2, 1, 1], "base:crusher"),
        ([2, 2, 2], "base:gear_small:z"),
        ([2, 2, 1], "base:crusher"),
    ]);
    assert_eq!(y.fault(w1), Some(GearFault::Overload));

    let w2_water = HOME.offset([0, -1, 3]);
    y.put_all(&[
        ([0, -1, 3], "base:water"),
        ([-1, -1, 3], "base:water"),
        ([0, 0, 3], "base:waterwheel_t0"),
    ]);
    for pos in [c1, c2, c3] {
        y.feed_ore(pos, 8);
    }
    assert_eq!(y.fault(w1), None);
    y.step_ms(4500, 50);
    let wet = [y.dust(c1), y.dust(c2), y.dust(c3)];
    assert!(wet.iter().all(|&n| n >= 3), "all 3 should run: {wet:?}");

    y.put(w2_water, "base:air");
    y.step_ms(4500, 50);
    assert_eq!([y.dust(c1), y.dust(c2), y.dust(c3)], wet);
    let factory = &y.state.industry.shop.factory;
    let turned = factory
        .cables
        .turned_cells(|p| factory.power.is_turning(factory.plant.grid(), p));
    assert!(
        !turned.contains(&c1),
        "dried under-capacity train must not turn"
    );

    y.put(w2_water, "base:water");
    y.step_ms(4500, 50);
    let resumed = [y.dust(c1), y.dust(c2), y.dust(c3)];
    assert!(resumed.iter().zip(wet).all(|(&a, b)| a > b));
    let factory = &y.state.industry.shop.factory;
    let turned = factory
        .cables
        .turned_cells(|p| factory.power.is_turning(factory.plant.grid(), p));
    assert!(
        turned.contains(&c1),
        "restored train should report turned cells"
    );
}

#[test]
fn crowded_too_fast_and_jam_stop_entire_train() {
    let mut y = Yard::new();
    let (wheel, large, c1) = build_base_train(&mut y);
    y.feed_ore(c1, 8);
    y.put(HOME.offset([1, 0, 2]), "base:gear_small:z");
    assert_eq!(y.fault(wheel), Some(GearFault::Crowded));
    assert_eq!(y.rpm(large), Some(0.0));
    y.step_ms(4500, 50);
    assert_eq!((y.dust(c1), y.state.motion(c1)), (0, Motion::Unpowered));
    y.put(HOME.offset([1, 0, 2]), "base:air");
    assert_eq!(y.fault(wheel), None);
    y.step_ms(4500, 50);
    assert!(y.dust(c1) >= 3);

    // 5 次大带小升速至 512 RPM (> 256) 触发 TooFast。
    let mut fast = Yard::new();
    fast.put(BlockPos::new(0, 3, 0), "base:water");
    fast.put(BlockPos::new(0, 4, 0), "base:waterwheel_t0");
    for step in 0..5_i64 {
        fast.put(BlockPos::new(step, 4 + step, 1 + step), "base:gear_large:z");
        fast.put(
            BlockPos::new(1 + step, 5 + step, 1 + step),
            "base:gear_small:z",
        );
    }
    assert_eq!(fast.fault(BlockPos::new(0, 4, 0)), Some(GearFault::TooFast));
    assert_eq!(fast.rpm(BlockPos::new(5, 9, 5)), Some(0.0));

    // 双动力源经升速链冲突触发 Jam。
    let mut jam = Yard::new();
    jam.put_all(&[
        ([0, -1, 0], "base:water"),
        ([-1, -1, 0], "base:water"),
        ([0, 0, 0], "base:waterwheel_t0"),
        ([0, 0, 1], "base:gear_large:z"),
        ([1, 1, 1], "base:gear_small:z"),
        ([2, 1, 1], "base:gear_small:z"),
        ([2, 1, 2], "base:gear_shaft:z"),
        ([2, 1, 3], "base:waterwheel_t0"),
    ]);
    assert_eq!(jam.fault(HOME), Some(GearFault::Jam));
    assert_eq!(jam.rpm(HOME.offset([0, 0, 1])), Some(0.0));
}

#[test]
fn same_train_conflicting_load_faces_jam_and_battery_stays_unboosted() {
    let mut y = Yard::new();
    y.put_all(&[
        ([0, -1, 0], "base:water"),
        ([-1, -1, 0], "base:water"),
        ([0, 0, 0], "base:waterwheel_t0"),
        ([0, 0, 1], "base:gear_large:z"),
        ([0, 0, 2], "base:gear_shaft:z"),
        ([0, 0, 3], "base:gear_corner_px_nz"),
        ([1, 0, 3], "base:gear_shaft:x"),
        ([2, 0, 3], "base:gear_shaft:x"),
        ([3, 0, 3], "base:gear_shaft:x"),
        ([4, 0, 3], "base:gear_corner_nx_py"),
        ([4, 1, 3], "base:gear_corner_ny_nz"),
        ([4, 1, 2], "base:gear_corner_nx_pz"),
        ([1, 1, 1], "base:gear_small:z"),
        ([1, 1, 2], "base:gear_corner_px_nz"),
        ([2, 1, 2], "base:gear_shaft:x"),
        ([3, 1, 2], "base:crusher"),
    ]);
    let crusher = HOME.offset([3, 1, 2]);
    y.feed_ore(crusher, 8);
    assert_eq!(y.fault(HOME), Some(GearFault::Jam));
    assert_eq!(y.fault(crusher), Some(GearFault::Jam));
    assert_eq!(y.rpm(crusher), Some(0.0));
    y.step_ms(4500, 50);
    assert_eq!(y.dust(crusher), 0);

    // 电池不接入齿轮负载。
    let mut b = Yard::new();
    b.put_all(&[
        ([0, -1, 0], "base:water"),
        ([0, 0, 0], "base:waterwheel_t0"),
        ([0, 0, 1], "base:gear_shaft:z"),
        ([0, 0, 2], "base:battery"),
    ]);
    let bat = HOME.offset([0, 0, 2]);
    assert_eq!(
        b.state.industry.shop.factory.cables.gear_train_at(bat),
        None
    );

    // 区块重载与步长切片确定性。
    let (mut a, mut c) = (Yard::new(), Yard::new());
    let ((_, _, ca), (_, _, cc)) = (build_base_train(&mut a), build_base_train(&mut c));
    a.feed_ore(ca, 8);
    c.feed_ore(cc, 8);
    let ev = [mw_world::WorldEvent::ChunkLoaded(HOME.chunk())];
    a.state.on_events(&a.world, &ev, &mut a.chests);
    a.step_ms(4500, 50);
    c.step_ms(4500, 500);
    assert_eq!(a.dust(ca), c.dust(cc));
    assert!(a.dust(ca) >= 3);
}
