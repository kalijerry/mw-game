//! 大件运输走工厂宿主：料和车进发运场，件沿路运到就位座；存档、拆场退料和用料账。

mod hall_kit;

use hall_kit::Hall;
use mw_factory_host::{HaulStall, JOBS};
use mw_save::DirStore;
use mw_world::{coord, BlockPos, Chunk, ChunkPos, AIR, CHUNK_SIZE};

const YARD: BlockPos = BlockPos::new(8, 8, 8);
const PAD: BlockPos = BlockPos::new(29, 8, 8);

fn open(store: Option<&mut DirStore>) -> Hall {
    let mut hall = Hall::open(store);
    for x in -1..=PAD.x / coord(CHUNK_SIZE) + 2 {
        for (y, z) in (0..3).flat_map(|y| (0..3).map(move |z| (y, z))) {
            hall.world
                .insert_chunk(ChunkPos::new(x, y, z), Chunk::filled(AIR));
        }
    }
    hall
}

/// 发运场和就位座之间一条三格宽的路，就位座南边一台重型吊机。
fn build(hall: &mut Hall) {
    for x in YARD.x + 1..PAD.x {
        for z in 0..3 {
            hall.put(BlockPos::new(x, 8, 8 + z), "haul_road");
            hall.put(BlockPos::new(x, 7, 8 + z), "haul_jig");
        }
    }
    hall.put(YARD, "haul_yard");
    hall.put(PAD, "haul_pad");
    hall.put(PAD.offset([0, 0, 6]), "haul_crane_heavy");
    hall.run(50);
}

fn supply(hall: &mut Hall) {
    let loads = JOBS[0].inputs.iter().copied();
    for (key, n) in loads.chain([("haul_flatbed", 1)]) {
        let item = hall.item(key);
        let put = |m: &mut mw_machine::Machine| m.input.insert(item, n);
        assert_eq!(
            hall.state.industry.with_machine(YARD, put),
            Some(n),
            "{key}"
        );
    }
}

#[test]
fn a_transformer_bank_rides_to_the_pad_and_survives_a_reload() {
    let dir = std::env::temp_dir().join(format!("mw-haul-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut hall = open(None);
    build(&mut hall);
    supply(&mut hall);
    hall.run(10_000);
    let before = hall.state.haul_view(YARD).unwrap();
    assert!(before.run.is_some(), "{:?}", before.stall);
    let mut store = DirStore::create(&dir, &hall.reg, Default::default()).unwrap();
    assert!(hall.state.save_domains(&mut store).is_empty());
    let now = hall.state.industry.now_ms();
    drop(hall);
    let mut back = open(Some(&mut store));
    back.state.align(now, &mut store).unwrap();
    build(&mut back);
    back.run(120_000);
    assert_eq!(back.output(PAD, "transformer_t4"), 4);
    let signals = back.state.take_haul_signals();
    assert!(signals.contains(&("haul:delivered/transformer".to_owned(), 1)));
    assert!(signals.contains(&("haul:whole".to_owned(), 1)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_yard_says_what_is_missing() {
    let mut hall = open(None);
    build(&mut hall);
    hall.run(2_000);
    let stall = hall.state.haul_view(YARD).unwrap().stall;
    assert_eq!(stall, Some(HaulStall::Material("plate_aluminum")));
}

#[test]
fn the_whole_bank_is_cheaper_than_building_four_on_the_bench() {
    let mut hall = open(None);
    let bench = BlockPos::new(2, 2, 2);
    hall.put(bench, "assembler");
    hall.run(50);
    let item = hall.item("transformer_t4");
    let recipes = hall.state.industry.shop.recipes_at(bench);
    let one = recipes
        .iter()
        .find(|r| r.outputs.iter().any(|o| o.0 == item))
        .expect("装配机能造变压器");
    for &(key, n) in JOBS[0].inputs {
        let id = hall.item(key);
        let each = one.inputs.iter().find(|i| i.0 == id);
        let each = each.unwrap_or_else(|| panic!("台架配方里没有 {key}")).1;
        assert!(n < each * 4, "{key}: {n} 不比 4×{each} 省");
    }
    assert_eq!(JOBS[0].output, ("transformer_t4", 4));
}
