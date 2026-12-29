//! 编号口位查询（`Blueprint::port_slots`）测试。

use mw_structure::process_sample_blueprint::{process_sample_blueprint_json, PROCESS_SAMPLE_CTRL};
use mw_structure::{Blueprint, Facing, PortKind};
use mw_world::{BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

fn registry() -> Registry {
    let mut reg = Registry::new();
    for name in [
        PROCESS_SAMPLE_CTRL,
        "base:port_item_in",
        "base:port_item_out",
        "base:port_supply",
    ] {
        reg.register(BlockDef::solid(name, 1)).unwrap();
    }
    for prefix in [
        "base:shell",
        "base:port_energy",
        "base:port_fluid_in",
        "base:port_fluid_out",
    ] {
        for t in 1..=7 {
            reg.register(BlockDef::solid(&format!("{prefix}_t{t}"), 1))
                .unwrap();
        }
    }
    reg
}

#[test]
fn port_slots_sorts_by_kind_and_index_and_omits_empty_optional_ports() {
    let reg = registry();
    let bp = Blueprint::from_json(&process_sample_blueprint_json(), &reg).unwrap();
    let mut world = World::new();
    for cx in -1..=1 {
        for cz in -1..=1 {
            world.insert_chunk(ChunkPos::new(cx, 0, cz), Chunk::filled(AIR));
        }
    }
    let origin = BlockPos::new(0, 4, 0);
    let set = |w: &mut World, off: [i32; 3], name: &str| {
        w.set_block(origin.offset(off), reg.lookup(name).unwrap());
    };
    set(&mut world, [0, 0, 0], PROCESS_SAMPLE_CTRL);
    set(&mut world, [0, -1, 0], "base:shell_t1");
    set(&mut world, [0, 0, -1], "base:port_item_in");
    set(&mut world, [0, 0, 1], "base:port_energy_t1");
    for k in 1..=3 {
        set(&mut world, [k, 0, 0], "base:shell_t1");
    }
    set(&mut world, [4, 0, 0], "base:port_item_out");

    // 可选口位全为空时只返回 3 个必选口位。
    let required = bp.port_slots(origin, Facing::North, 3, &world);
    assert_eq!(
        required,
        vec![
            (origin.offset([0, 0, -1]), PortKind::ItemIn, 0),
            (origin.offset([4, 0, 0]), PortKind::ItemOut, 0),
            (origin.offset([0, 0, 1]), PortKind::Power, 0),
        ]
    );

    // 仅装 1 号流体入口与耗材口（留空 0 号流体入口与流体出口）。
    set(&mut world, [-1, 1, 0], "base:port_fluid_in_t1");
    set(&mut world, [-1, 0, 0], "base:port_supply");
    let partial = bp.port_slots(origin, Facing::North, 3, &world);
    assert_eq!(
        partial,
        vec![
            (origin.offset([0, 0, -1]), PortKind::ItemIn, 0),
            (origin.offset([4, 0, 0]), PortKind::ItemOut, 0),
            (origin.offset([-1, 1, 0]), PortKind::FluidIn, 1),
            (origin.offset([0, 0, 1]), PortKind::Power, 0),
            (origin.offset([-1, 0, 0]), PortKind::Supply, 0),
        ]
    );

    // 再补上 0 号流体入口与 0 号流体出口，按 (kind, index) 升序排列。
    set(&mut world, [0, 1, 0], "base:port_fluid_in_t1");
    set(&mut world, [-1, -1, 0], "base:port_fluid_out_t1");
    let full = bp.port_slots(origin, Facing::North, 3, &world);
    assert_eq!(
        full,
        vec![
            (origin.offset([0, 0, -1]), PortKind::ItemIn, 0),
            (origin.offset([4, 0, 0]), PortKind::ItemOut, 0),
            (origin.offset([0, 1, 0]), PortKind::FluidIn, 0),
            (origin.offset([-1, 1, 0]), PortKind::FluidIn, 1),
            (origin.offset([-1, -1, 0]), PortKind::FluidOut, 0),
            (origin.offset([0, 0, 1]), PortKind::Power, 0),
            (origin.offset([-1, 0, 0]), PortKind::Supply, 0),
        ]
    );
}
