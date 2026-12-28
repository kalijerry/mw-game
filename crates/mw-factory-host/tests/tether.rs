//! 缆绳锚点走工厂宿主：缆段从进货格取，放缆按游戏时间，通缆后爬升器取货舱，会车站多放一台车，存档读回进度。

mod hall_kit;

use hall_kit::Hall;
use mw_factory_host::{Anchor, TetherStall};
use mw_save::DirStore;
use mw_world::{BlockPos, Chunk, ChunkPos, AIR};

const AT: BlockPos = BlockPos::new(8, 8, 8);

fn open() -> Hall {
    let mut hall = Hall::open(None);
    for (x, y, z) in (-1..=1).flat_map(|x| [(x, 0, -1), (x, 0, 0), (x, 0, 1)]) {
        hall.world
            .insert_chunk(ChunkPos::new(x, y, z), Chunk::filled(AIR));
    }
    hall
}

fn give(hall: &mut Hall, name: &str, n: u32) {
    let id = hall.item(name);
    let put = |m: &mut mw_machine::Machine| m.input.insert(id, n);
    assert_eq!(hall.state.industry.with_machine(AT, put), Some(n));
}

#[test]
fn an_anchor_lowers_one_segment_per_minute_and_needs_power() {
    let mut hall = open();
    hall.put(AT, "tether_anchor_t6");
    hall.run(100);
    let view = hall.state.tether_view(AT).expect("锚点认出来了");
    assert_eq!((view.anchor, view.segments), (Anchor::Plain, 38));
    give(&mut hall, "tether_segment", 3);
    // 没接电：说缺电，一段也不放。
    hall.run(120_000);
    let view = hall.state.tether_view(AT).unwrap();
    assert_eq!((view.lowered, view.stall), (0, Some(TetherStall::Power)));
    hall.put(AT.offset([-1, 0, 0]), "cable_t6");
    hall.put(AT.offset([-2, 0, 0]), "creative_source");
    hall.run(150_000);
    let view = hall.state.tether_view(AT).unwrap();
    assert_eq!(view.lowered, 2);
    assert!(view.progress_ms > 0 && view.stall.is_none());
    hall.run(60_000);
    let view = hall.state.tether_view(AT).unwrap();
    assert_eq!(
        (view.lowered, view.stall),
        (3, Some(TetherStall::NoSegment))
    );

    let dir = std::env::temp_dir().join(format!("mw-tether-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut store = DirStore::create(&dir, &hall.reg, Default::default()).unwrap();
    assert!(hall.state.save_domains(&mut store).is_empty());
    let now = hall.state.industry.now_ms();
    let mut again = Hall::open(Some(&mut store));
    again.state.align(now, &mut store).unwrap();
    assert_eq!(again.state.tether_view(AT).map(|v| v.lowered), Some(3));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_finished_cable_takes_a_climber_and_then_pods() {
    let mut hall = open();
    hall.put(AT, "tether_anchor_t6");
    hall.put(AT.offset([-1, 0, 0]), "cable_t6");
    hall.put(AT.offset([-2, 0, 0]), "creative_source");
    hall.run(100);
    give(&mut hall, "tether_segment", 38);
    hall.run(38 * 60_000 + 1_000);
    let view = hall.state.tether_view(AT).unwrap();
    assert_eq!(view.stall, Some(TetherStall::NoClimber));
    give(&mut hall, "tether_climber", 1);
    give(&mut hall, "tether_pod_water", 1);
    hall.run(10_000);
    let view = hall.state.tether_view(AT).unwrap();
    assert!(view.climbers == 1 && view.cars[0].is_some() && view.stall.is_none());
    // 车在路上时送来会车站和第二台车：车回到地面才装。
    give(&mut hall, "tether_station", 1);
    give(&mut hall, "tether_climber", 1);
    hall.run(2 * 38 * 60_000);
    let view = hall.state.tether_view(AT).unwrap();
    assert_eq!((view.stations, view.climbers), (1, 2));
    assert_eq!(view.stall, Some(TetherStall::NoPod));

    // 轨道站还没对接：加工舱上去收不下，原舱带回出货格。
    give(&mut hall, "tether_pod_crystal", 1);
    hall.run(3 * 38 * 60_000);
    let id = hall.item("tether_pod_crystal");
    let kept = hall
        .state
        .industry
        .read_machine(AT, |unit| unit.output.count(id));
    assert_eq!(kept, Some(1));

    let dir = std::env::temp_dir().join(format!("mw-tether2-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut store = DirStore::create(&dir, &hall.reg, Default::default()).unwrap();
    assert!(hall.state.save_domains(&mut store).is_empty());
    let now = hall.state.industry.now_ms();
    let mut again = Hall::open(Some(&mut store));
    again.state.align(now, &mut store).unwrap();
    let read = again
        .state
        .tether_view(AT)
        .map(|v| (v.stations, v.climbers));
    assert_eq!(read, Some((1, 2)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_dock_is_built_up_the_cable_and_sends_big_parts_down() {
    let mut hall = open();
    hall.put(AT, "tether_anchor_t6");
    hall.put(AT.offset([-1, 0, 0]), "cable_t6");
    hall.put(AT.offset([-2, 0, 0]), "creative_source");
    hall.run(100);
    give(&mut hall, "tether_segment", 38);
    hall.run(38 * 60_000 + 1_000);
    give(&mut hall, "tether_climber", 1);
    give(&mut hall, "tether_core", 1);
    give(&mut hall, "tether_pod_dock", 4);
    hall.run(12 * 38 * 60_000);
    assert_eq!(hall.state.tether_view(AT).map(|v| v.dock), Some(4));

    // 装配要轨道站有电有氧；没对接时原舱带回。
    give(&mut hall, "tether_pod_assembly", 1);
    hall.run(3 * 38 * 60_000);
    let id = hall.item("tether_pod_assembly");
    let kept = hall
        .state
        .industry
        .read_machine(AT, |unit| unit.output.count(id));
    assert_eq!(kept, Some(1));
}
