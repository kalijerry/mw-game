//! 压板线排得对不对：四个朝向、一到三台机架、缺件、反向、未载入。

use mw_machine::machine_bodies::register_hulls;
use mw_machine::press_line::{Found, Part, Parts, LINE_RUNS, PRESS};
use mw_world::body::turned;
use mw_world::{
    BlockAccess, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR,
};

const START: BlockPos = BlockPos::new(8, 4, 8);

fn world() -> (Registry, World, Parts) {
    let mut reg = Registry::new();
    register_hulls(&mut reg).unwrap();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    let parts = Parts::new(&reg);
    (reg, world, parts)
}

fn put(reg: &Registry, world: &mut World, at: BlockPos, name: &str, turn: u8) {
    let first = reg.lookup(name).unwrap();
    world.set_block(at, BlockId(first.0 + u32::from(turn)));
}

/// 从加热炉起依次排开，返回每台的主格。
fn row(reg: &Registry, world: &mut World, names: &[&str], turn: u8) -> Vec<BlockPos> {
    let at = |k: usize| START.offset(turned([k as i32, 0, 0], turn));
    for (k, name) in names.iter().enumerate() {
        put(reg, world, at(k), name, turn);
    }
    (0..names.len()).map(at).collect()
}

const FURNACE: &str = "base:mill_furnace";
const STAND: &str = "base:mill_stand";
const COILER: &str = "base:mill_coiler";

#[test]
fn every_length_forms_in_every_direction_and_is_seen_from_every_part() {
    for turn in 0..4 {
        for (stands, press) in [(1, 0), (2, 0), (2, 1), (3, 0), (3, 1), (3, 2)] {
            let (reg, mut w, parts) = world();
            let mut names = vec![FURNACE];
            names.extend((0..stands).map(|k| if k == press { PRESS } else { STAND }));
            names.push(COILER);
            let homes = row(&reg, &mut w, &names, turn);
            for &home in &homes {
                let Found::Line(line) = parts.line(&w, home) else {
                    panic!("朝向 {turn}、{stands} 台机架应当成线");
                };
                assert_eq!(line.press, homes[press + 1]);
                assert_eq!((line.start, line.stands, line.turn), (START, stands, turn));
                assert_eq!(line.homes().collect::<Vec<_>>(), homes);
                assert_eq!(line.runs(), LINE_RUNS[stands - 1]);
            }
        }
    }
}

#[test]
fn wrong_rows_do_not_form() {
    let bad: [&[&str]; 6] = [
        &[PRESS],
        &[FURNACE, PRESS],
        &[FURNACE, STAND, COILER],
        &[FURNACE, PRESS, PRESS, COILER],
        &[FURNACE, PRESS, STAND, STAND, STAND, COILER],
        &[COILER, PRESS, FURNACE],
    ];
    for names in bad {
        let (reg, mut w, parts) = world();
        for home in row(&reg, &mut w, names, 0) {
            assert_eq!(parts.line(&w, home), Found::Broken, "{names:?}");
        }
    }
    // 有一台转了向也不算。
    let (reg, mut w, parts) = world();
    let homes = row(&reg, &mut w, &[FURNACE, PRESS, COILER], 0);
    put(&reg, &mut w, homes[2], COILER, 2);
    assert_eq!(parts.line(&w, homes[1]), Found::Broken);
}

#[test]
fn a_row_cut_by_an_unloaded_chunk_is_undecided() {
    let (reg, mut w, parts) = world();
    let edge = BlockPos::new(mw_world::CHUNK_SIZE - 1, 4, 8);
    put(&reg, &mut w, edge.offset([-1, 0, 0]), FURNACE, 0);
    put(&reg, &mut w, edge, PRESS, 0);
    assert_eq!(parts.line(&w, edge), Found::Unloaded);
    assert_eq!(parts.of(w.block(edge).unwrap()), Some((Part::Press, 0)));
}
