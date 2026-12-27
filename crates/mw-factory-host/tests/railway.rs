//! 一条货运线走工厂宿主：货从一头车站进，从另一头出；设线路的命令、存档和拆站退货。

mod hall_kit;

use hall_kit::Hall;
use mw_factory_host::{FactoryView, Loco, RailSetting, RailStall};
use mw_mod_factory::{FactoryRead, FactoryStage, Kind};
use mw_runtime::action::Stage;
use mw_save::DirStore;
use mw_world::{coord, BlockPos, Chunk, ChunkPos, AIR, CHUNK_SIZE};

const HOME: BlockPos = BlockPos::new(8, 8, 8);
const FAR: BlockPos = BlockPos::new(108, 8, 8);

fn open(store: Option<&mut DirStore>) -> Hall {
    let mut hall = Hall::open(store);
    for x in -2..=FAR.x / coord(CHUNK_SIZE) + 2 {
        for (y, z) in (0..3).flat_map(|y| (0..3).map(move |z| (y, z))) {
            hall.world
                .insert_chunk(ChunkPos::new(x, y, z), Chunk::filled(AIR));
        }
    }
    hall
}

/// 两座车站，轨道在它们南边一格。
fn build(hall: &mut Hall) {
    for x in HOME.x - 2..=FAR.x + 2 {
        hall.put(BlockPos::new(x, HOME.y, HOME.z + 1), "rail_track:east");
    }
    hall.put(HOME, "rail_station");
    hall.put(FAR, "rail_station");
    hall.put(HOME.offset([1, 0, -1]), "rail_chute");
    hall.put(FAR.offset([-1, 0, -1]), "rail_tippler");
    hall.run(50);
}

fn stage(pos: BlockPos, item: &str) -> FactoryStage {
    let mut bytes = vec![1, 1, 0, 0, 0, Kind::Configure.code()];
    mw_world::put_pos(&mut bytes, pos);
    bytes.extend((item.len() as u16).to_le_bytes());
    bytes.extend(item.as_bytes());
    bytes.extend(1u32.to_le_bytes());
    FactoryStage::decode(&bytes).unwrap()
}

fn insert(hall: &mut Hall, key: &str, n: u32) {
    let item = hall.item(key);
    let put = |m: &mut mw_machine::Machine| m.input.insert(item, n);
    assert_eq!(
        hall.state.industry.with_machine(HOME, put),
        Some(n),
        "{key}"
    );
}

fn supply(hall: &mut Hall) {
    insert(hall, "rail_loco_steam", 1);
    insert(hall, "rail_wagon_bulk", 2);
    insert(hall, "coal", 64);
    let water = hall.state.industry.shop.fluid_id("water").unwrap();
    let pour = |m: &mut mw_machine::Machine| m.tanks_in[0].write().unwrap().fill(water, 16_000);
    let poured = hall.state.industry.with_machine(HOME, pour).unwrap();
    assert_eq!(poured, Ok(16_000));
    insert(hall, "gravel", 600);
}

#[test]
fn cargo_put_in_at_one_station_comes_out_at_the_other() {
    let mut hall = open(None);
    build(&mut hall);
    let view = FactoryView::new(&hall.state, 0);
    assert!(view.configurable([HOME.x, HOME.y, HOME.z], "rline:7"));
    assert!(!view.configurable([HOME.x, HOME.y, HOME.z], "rline:1000"));
    assert!(!view.configurable([HOME.x, HOME.y, HOME.z + 1], "rline:7"));
    for station in [HOME, FAR] {
        assert_eq!(
            hall.state.apply_stage(&stage(station, "rline:7")),
            Ok(vec![1])
        );
    }
    hall.run(100);
    supply(&mut hall);
    hall.run(120_000);
    assert_eq!(hall.output(FAR, "gravel"), 600);
    assert_eq!(hall.output(FAR, "ash"), 2, "往返一趟的灰渣卸在对面");
    let seen = hall.state.rail_view(HOME).unwrap();
    assert_eq!(seen.train.unwrap().0, Loco::Steam);
}

#[test]
fn a_saved_line_carries_on() {
    let dir = std::env::temp_dir().join(format!("mw-railway-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut hall = open(None);
    build(&mut hall);
    for station in [HOME, FAR] {
        assert!(hall.state.set_rail(station, RailSetting::Line(3)));
    }
    hall.run(100);
    supply(&mut hall);
    hall.run(25_000);
    let before = hall.state.rail_view(HOME).unwrap();
    assert!(before.running, "{:?}", before.stall);
    let mut store = DirStore::create(&dir, &hall.reg, Default::default()).unwrap();
    assert!(hall.state.save_domains(&mut store).is_empty());
    let now = hall.state.industry.now_ms();
    drop(hall);
    let mut back = open(Some(&mut store));
    back.state.align(now, &mut store).unwrap();
    let after = back.state.rail_view(HOME).unwrap();
    assert_eq!(after.train, before.train);
    assert_eq!(after.line, 3);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_station_names_what_is_missing() {
    let mut hall = open(None);
    build(&mut hall);
    hall.run(2_000);
    let stall = |h: &Hall| h.state.rail_view(HOME).unwrap().stall;
    assert_eq!(stall(&hall), Some(RailStall::NoLine));
    for station in [HOME, FAR] {
        assert!(hall.state.set_rail(station, RailSetting::Line(1)));
    }
    hall.run(2_000);
    assert_eq!(stall(&hall), Some(RailStall::NoTrain));
}
