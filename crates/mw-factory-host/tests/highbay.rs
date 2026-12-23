//! 立体仓库走工厂宿主：货从操作台进货格进、按发货单从出货格出；载货台、存档和联机命令。

mod hall_kit;

use hall_kit::Hall;
use mw_factory_host::{bay_item, BayStall};
use mw_mod_factory::FactoryStage;
use mw_runtime::action::Stage;
use mw_save::DirStore;
use mw_world::{BlockPos, Chunk, ChunkPos, AIR};

const DESK: BlockPos = BlockPos::new(8, 8, 8);
/// 堆垛机在操作台东边四格，朝北放：巷道向南伸出去。
const CRANE: BlockPos = BlockPos::new(12, 8, 8);

fn open(store: Option<&mut DirStore>) -> Hall {
    let mut hall = Hall::open(store);
    for x in -2..=3 {
        for (y, z) in (0..2).flat_map(|y| (-2..=3).map(move |z| (y, z))) {
            hall.world
                .insert_chunk(ChunkPos::new(x, y, z), Chunk::filled(AIR));
        }
    }
    hall
}

/// 操作台、线缆电源、堆垛机和两侧各三格两层的货架。
fn warehouse() -> Hall {
    let mut hall = open(None);
    hall.put(DESK, "warehouse_desk_t4");
    hall.put(DESK.offset([-1, 0, 0]), "cable_t4");
    hall.put(DESK.offset([-2, 0, 0]), "creative_source");
    hall.put(CRANE, "stacker_crane_t4");
    for (x, y, z) in (0..12).map(|n| (n % 2 * 2 - 1, n / 2 % 2, n / 4 + 2)) {
        hall.put(CRANE.offset([x, y, z]), "high_rack_t4");
    }
    hall.run(100);
    hall
}

fn give(hall: &mut Hall, item: &str, n: u32) {
    let id = hall.item(item);
    let put = |m: &mut mw_machine::Machine| m.input.insert(id, n);
    assert_eq!(hall.state.industry.with_machine(DESK, put), Some(n));
}

fn stage(spec: &str) -> FactoryStage {
    let mut bytes = vec![1, 1, 0, 0, 0, mw_mod_factory::Kind::Configure.code()];
    for v in [DESK.x, DESK.y, DESK.z] {
        bytes.extend(v.to_le_bytes());
    }
    bytes.extend((spec.len() as u16).to_le_bytes());
    bytes.extend(spec.as_bytes());
    bytes.extend(1u32.to_le_bytes());
    FactoryStage::decode(&bytes).unwrap()
}

#[test]
fn goods_are_shelved_and_shipped_again_on_order() {
    let mut hall = warehouse();
    let view = hall.state.bay_view(DESK).unwrap();
    assert_eq!((view.cells, view.stall), (12, None));
    give(&mut hall, "iron_plate", 100);
    hall.run(200);
    let marks = hall.state.cart_marks([12, 8, 8], 48);
    assert_eq!(marks.len(), 1);
    assert_eq!(marks[0].count, 64);
    hall.run(20_000);
    assert_eq!(hall.output(DESK, "iron_plate"), 0);
    let iron = hall.item("iron_plate");
    assert_eq!(hall.state.bay_view(DESK).unwrap().stored[&iron], 100);
    let key = hall.state.item_key(iron).unwrap();
    assert_eq!(
        hall.state.apply_stage(&stage(&bay_item(Some(&key)))),
        Ok(vec![1])
    );
    hall.run(20_000);
    assert_eq!(hall.output(DESK, "iron_plate"), 100);
}

#[test]
fn no_power_says_so_and_a_saved_warehouse_carries_on() {
    let mut hall = warehouse();
    give(&mut hall, "iron_plate", 64);
    hall.run(200);
    let dir = std::env::temp_dir().join(format!("mw-highbay-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut store = DirStore::create(&dir, &hall.reg, Default::default()).unwrap();
    assert!(hall.state.save_domains(&mut store).is_empty());
    let before = hall.state.bay_view(DESK).unwrap();
    let now = hall.state.industry.now_ms();
    let mut again = open(Some(&mut store));
    again.state.align(now, &mut store).unwrap();
    assert_eq!(again.state.bay_view(DESK), Some(before));
    let _ = std::fs::remove_dir_all(&dir);

    hall.world.set_block(DESK.offset([-1, 0, 0]), AIR);
    hall.run(100);
    let view = hall.state.bay_view(DESK).unwrap();
    assert_eq!(view.stall, Some(BayStall::Power));
}

/// 照图纸搭出来的库房认得全部货位，四个朝向都一样。
#[test]
fn the_print_builds_a_working_warehouse_whichever_way_it_faces() {
    let (_, print) = mw_factory_host::hall_prints_of("base:warehouse_desk_t4:east")
        .next()
        .expect("操作台有图纸");
    for turn in 0..4 {
        let mut hall = open(None);
        hall.put(DESK, "warehouse_desk_t4");
        let plan = print.plan(&hall.reg, DESK, turn, |_| Some(AIR)).unwrap();
        for (pos, block) in plan.gaps() {
            hall.world.set_block(pos, block);
        }
        hall.run(100);
        let view = hall.state.bay_view(DESK).unwrap();
        // 图上的墙外电源由玩家接，这里只核对货位。
        assert_eq!(view.cells, 144, "朝向 {turn}");
    }
}
