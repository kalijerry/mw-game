//! `mw-machine` 齿轮传动接线集成测试：验证啮合变速转向、负载共享与过载恢复、
//! 异速反向卡死、超速边界、断开隔离、非法零件忽略、步长无关性与 64 位远坐标确定性。

use mw_machine::{
    Factory, FreeModel, GearAxis, GearFault, GearPart, GearSide, GeneratorKind, MachineKind, Plant,
};
use mw_power::{FlowAllocator, Grid, GridSpec};
use mw_world::{
    coord, BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR,
};
use std::collections::BTreeSet;

const FAR_CHUNK_X: i64 = 300_000_000;
const BASE_TRAIN: [([i64; 3], &str); 7] = [
    ([0, -1, 0], "base:water"),
    ([0, 0, 0], "base:wheel"),
    ([0, 0, 1], "base:gear_large:z"),
    ([1, 1, 1], "base:gear_small:z"),
    ([2, 1, 1], "base:gear_small:z"),
    ([2, 1, 2], "base:gear_corner_nz_px"),
    ([3, 1, 2], "base:mill"),
];

fn setup(chunk_x: i64, chunk_z: i64) -> (Registry, World, Factory, BlockPos) {
    let mut reg = Registry::new();
    for (idx, name) in [
        "base:water",
        "base:wheel",
        "base:gear_large:z",
        "base:gear_small:z",
        "base:gear_corner_nz_px",
        "base:gear_corner_nz_ny",
        "base:gear_corner_py_nx",
        "base:mill",
    ]
    .iter()
    .enumerate()
    {
        reg.register(BlockDef::solid(name, idx as u32)).unwrap();
    }
    let look = |name| reg.lookup(name).unwrap();
    let mut f = Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(FlowAllocator),
    ));
    f.cables.register_direct_drive(look("base:wheel"));
    let corner = |a, ap, b, bp| GearPart::Corner(GearSide::new(a, ap), GearSide::new(b, bp));
    for (name, part) in [
        ("base:gear_large:z", GearPart::Large(GearAxis::Z)),
        ("base:gear_small:z", GearPart::Small(GearAxis::Z)),
        (
            "base:gear_corner_nz_px",
            corner(GearAxis::Z, false, GearAxis::X, true),
        ),
        (
            "base:gear_corner_nz_ny",
            corner(GearAxis::Z, false, GearAxis::Y, false),
        ),
        (
            "base:gear_corner_py_nx",
            corner(GearAxis::Y, true, GearAxis::X, false),
        ),
    ] {
        f.cables.register_gear_part(look(name), part);
    }
    f.power.register_liquid(look("base:water"));
    let gen = GeneratorKind {
        tier: 0,
        width: 1,
        max_output: 4,
        priority: 1,
        fuel: None,
        free: Some(FreeModel::Flow { num: 1, den: 1 }),
    };
    f.power.register_generator(look("base:wheel"), gen);
    let mill = MachineKind {
        tier: 1,
        slots: 1,
        width: 1,
        input_cap: 64,
        output_cap: 64,
        tanks_in: vec![],
        tanks_out: vec![],
    };
    f.machines.register(look("base:mill"), mill);
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(chunk_x, 0, chunk_z), Chunk::filled(AIR));
    world.drain_events();
    let origin = BlockPos::new(chunk_x * 16 + 4, coord(4), chunk_z * 16 + 4);
    (reg, world, f, origin)
}

fn id(reg: &Registry, name: &str) -> BlockId {
    reg.lookup(name).unwrap()
}

fn sync(world: &mut World, f: &mut Factory) {
    let ev = world.drain_events();
    f.on_events(world, &ev);
}

fn shift(origin: BlockPos, d: [i64; 3]) -> BlockPos {
    BlockPos::new(origin.x + d[0], origin.y + d[1], origin.z + d[2])
}

fn place(world: &mut World, reg: &Registry, origin: BlockPos, items: &[([i64; 3], &str)]) {
    for &(d, name) in items {
        world.set_block(shift(origin, d), id(reg, name));
    }
}

fn turned(f: &Factory) -> BTreeSet<BlockPos> {
    f.cables
        .turned_cells(|p| f.power.is_turning(f.plant.grid(), p))
}

#[test]
fn meshing_corner_turn_and_invalid_part_registration() {
    let (reg, mut world, mut f, origin) = setup(0, 0);
    let at = |d| shift(origin, d);

    // 传入动力源或负载到 register_gear_part 必须被安全忽略。
    let (fake_src, fake_load) = (BlockId(900), BlockId(901));
    f.cables.register_gear_part(
        fake_src,
        GearPart::Source {
            rpm: 16.0,
            capacity: 512.0,
        },
    );
    f.cables
        .register_gear_part(fake_load, GearPart::Load { impact: 8.0 });
    assert!(!f.cables.is_drive_part(fake_src) && !f.cables.is_drive_part(fake_load));

    // 水车 -> 大齿轮(16) -> 小齿轮(-32) -> 小齿轮(+32) -> 转角齿轮 -> 机器。
    place(&mut world, &reg, origin, &BASE_TRAIN);
    sync(&mut world, &mut f);

    assert_eq!(f.cables.gear_fault(at([0, 0, 0])), None);
    assert_eq!(f.cables.gear_rpm(at([0, 0, 1])), Some(16.0));
    assert_eq!(f.cables.gear_rpm(at([1, 1, 1])), Some(-32.0));
    assert_eq!(f.cables.gear_rpm(at([2, 1, 1])), Some(32.0));
    assert!(f.cables.gear_turning(at([2, 1, 2])).is_some());

    let (train, fault) = f.cables.gear_train_at(at([0, 0, 0])).unwrap();
    assert_eq!(fault, None);
    assert_eq!((train.capacity, train.demand), (512.0, 256.0));
    assert_eq!((train.load_ratio(), train.loads.len()), (Some(0.5), 1));
    assert!(turned(&f).contains(&at([3, 1, 2])));
}

#[test]
fn overload_recovery_and_disconnect_sever_downstream() {
    let (reg, mut world, mut f, origin) = setup(0, 0);
    let at = |d| shift(origin, d);

    // 单水车容量 512；3 台机器在 32 RPM 下需求 768 -> Overload。
    let layout = [
        ([0, -1, 0], "base:water"),
        ([0, 0, 0], "base:wheel"),
        ([0, 0, 1], "base:gear_large:z"),
        ([1, 1, 1], "base:gear_small:z"),
        ([2, 1, 1], "base:gear_small:z"),
        ([2, 2, 1], "base:gear_small:z"),
        ([1, 1, 2], "base:mill"),
        ([2, 1, 2], "base:mill"),
        ([2, 2, 2], "base:mill"),
    ];
    place(&mut world, &reg, origin, &layout);
    sync(&mut world, &mut f);

    assert_eq!(
        f.cables.gear_fault(at([0, 0, 0])),
        Some(GearFault::Overload)
    );
    assert_eq!(f.cables.gear_rpm(at([0, 0, 0])), Some(0.0));
    assert_eq!(f.cables.gear_rpm(at([1, 1, 1])), Some(0.0));
    let on = turned(&f);
    assert!([[1, 1, 2], [2, 1, 2], [2, 2, 2]]
        .iter()
        .all(|&d| !on.contains(&at(d))));

    // 拆掉第 3 台机器后总需求 512 == 容量，立即恢复运转。
    world.set_block(at([2, 2, 2]), AIR);
    sync(&mut world, &mut f);
    let (train, fault) = f.cables.gear_train_at(at([0, 0, 0])).unwrap();
    assert_eq!(
        (fault, train.demand, train.load_ratio()),
        (None, 512.0, Some(1.0))
    );
    let on = turned(&f);
    assert!(on.contains(&at([1, 1, 2])) && on.contains(&at([2, 1, 2])));

    // 拆掉中间小齿轮，下游孤立段被彻底剥离。
    world.set_block(at([2, 1, 1]), AIR);
    sync(&mut world, &mut f);
    assert_eq!(f.cables.gear_train_at(at([2, 2, 1])), None);
    assert_eq!(f.cables.gear_rpm(at([2, 2, 1])), None);
    let (train, fault) = f.cables.gear_train_at(at([0, 0, 0])).unwrap();
    assert_eq!((fault, train.demand), (None, 256.0));
}

#[test]
fn reverse_load_conflict_triggers_jam() {
    let (reg, mut world, mut f, origin) = setup(0, 0);
    let at = |d| shift(origin, d);

    // 同一台机器同时被 16 RPM 大齿轮直面与经转角齿轮绕回的 32 RPM 小齿轮支路驱动 -> Jam。
    let layout = [
        ([0, -1, 0], "base:water"),
        ([0, 0, 0], "base:wheel"),
        ([0, 0, 1], "base:gear_large:z"),
        ([0, 0, 2], "base:mill"),
        ([1, 1, 1], "base:gear_small:z"),
        ([1, 1, 2], "base:gear_corner_nz_ny"),
        ([1, 0, 2], "base:gear_corner_py_nx"),
    ];
    place(&mut world, &reg, origin, &layout);
    sync(&mut world, &mut f);

    assert_eq!(f.cables.gear_fault(at([0, 0, 0])), Some(GearFault::Jam));
    assert_eq!(f.cables.gear_rpm(at([0, 0, 2])), Some(0.0));
    assert!(!turned(&f).contains(&at([0, 0, 2])));
}

#[test]
fn too_fast_chain_stops_at_max_rpm_boundary() {
    let (reg, mut world, mut f, origin) = setup(0, 0);
    let at = |d| shift(origin, d);

    // 5 级大->小倍速：16 -> -32 -> +64 -> -128 -> +256 -> -512 (超限 TooFast)。
    place(
        &mut world,
        &reg,
        origin,
        &[([0, -1, 0], "base:water"), ([0, 0, 0], "base:wheel")],
    );
    for k in 0..5_i64 {
        world.set_block(at([k, k, k + 1]), id(&reg, "base:gear_large:z"));
        world.set_block(at([k + 1, k + 1, k + 1]), id(&reg, "base:gear_small:z"));
    }
    sync(&mut world, &mut f);
    assert_eq!(f.cables.gear_fault(at([0, 0, 0])), Some(GearFault::TooFast));
    assert_eq!(f.cables.gear_rpm(at([0, 0, 0])), Some(0.0));
    assert_eq!(f.cables.gear_rpm(at([5, 5, 5])), Some(0.0));

    // 移除最后一级小齿轮后，末级精确停在 +256.0 RPM 边界并正常运行。
    world.set_block(at([5, 5, 5]), AIR);
    sync(&mut world, &mut f);
    assert_eq!(f.cables.gear_fault(at([0, 0, 0])), None);
    assert_eq!(f.cables.gear_rpm(at([4, 4, 4])), Some(256.0));
}

#[test]
fn step_size_and_far_64_bit_coords_are_deterministic() {
    let build = |cx: i64, cz: i64| {
        let (reg, mut world, mut f, origin) = setup(cx, cz);
        place(&mut world, &reg, origin, &BASE_TRAIN);
        sync(&mut world, &mut f);
        (f, origin)
    };

    let (mut coarse, o_near) = build(0, 0);
    let (mut fine, _) = build(0, 0);
    for t in (5_000..=20_000).step_by(5_000) {
        coarse.tick_to(t).unwrap();
    }
    for t in (250..=20_000).step_by(250) {
        fine.tick_to(t).unwrap();
    }
    assert_eq!(coarse.plant.flows(), fine.plant.flows());
    assert_eq!(
        coarse.cables.gear_train_at(o_near),
        fine.cables.gear_train_at(o_near)
    );
    assert_eq!(
        coarse.cables.gear_rpm(shift(o_near, [1, 1, 1])),
        fine.cables.gear_rpm(shift(o_near, [1, 1, 1]))
    );

    // 远坐标（x 远超 i32::MAX）与原点结果逐项一致。
    let (far, o_far) = build(FAR_CHUNK_X, -FAR_CHUNK_X);
    assert!(o_far.x > i64::from(i32::MAX));
    let (nt, nf) = coarse.cables.gear_train_at(o_near).unwrap();
    let (ft, ff) = far.cables.gear_train_at(o_far).unwrap();
    assert_eq!(
        (nf, nt.capacity, nt.demand, nt.loads.len()),
        (ff, ft.capacity, ft.demand, ft.loads.len())
    );
    for d in [[0, 0, 1], [1, 1, 1], [2, 1, 1], [2, 1, 2]] {
        let a = coarse.cables.gear_turning(shift(o_near, d)).unwrap();
        let b = far.cables.gear_turning(shift(o_far, d)).unwrap();
        assert_eq!((a.rpm, a.angle_turns(7.5)), (b.rpm, b.angle_turns(7.5)));
    }
}
