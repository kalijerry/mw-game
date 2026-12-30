//! `mw-machine` 齿轮传动接线测试：验证 64 位坐标、`turned_cells` 随故障清零、
//! 以及不含 `gear_*` 的旧直传轴不被齿轮解算接管。

use mw_machine::{
    CableKind, Factory, GearAxis, GearFault, GearPart, GeneratorKind, MachineKind, Plant,
};
use mw_power::{FlowAllocator, Grid, GridSpec};
use mw_world::{coord, BlockDef, BlockPos, Chunk, ChunkPos, Registry, World, AIR};

fn setup_factory() -> (Registry, World, Factory) {
    let mut reg = Registry::new();
    let water = reg.register(BlockDef::solid("base:water", 0)).unwrap();
    let wheel = reg.register(BlockDef::solid("base:wheel", 1)).unwrap();
    let gear_shaft_z = reg
        .register(BlockDef::solid("base:gear_shaft:z", 2))
        .unwrap();
    let gear_large_z = reg
        .register(BlockDef::solid("base:gear_large:z", 3))
        .unwrap();
    let gear_small_z = reg
        .register(BlockDef::solid("base:gear_small:z", 4))
        .unwrap();
    let old_shaft_z = reg
        .register(BlockDef::solid("base:drive_shaft:z", 5))
        .unwrap();
    let mill = reg.register(BlockDef::solid("base:mill", 6)).unwrap();
    let wire = reg.register(BlockDef::solid("base:wire", 7)).unwrap();
    let mut f = Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(FlowAllocator),
    ));
    f.cables.register(
        wire,
        CableKind {
            rated_tier: 1,
            capacity: 60,
        },
    );
    f.cables.register_direct_drive(wheel);
    f.cables.register_drive_shaft(old_shaft_z, 2);
    f.cables
        .register_gear_part(gear_shaft_z, GearPart::Shaft(GearAxis::Z));
    f.cables
        .register_gear_part(gear_large_z, GearPart::Large(GearAxis::Z));
    f.cables
        .register_gear_part(gear_small_z, GearPart::Small(GearAxis::Z));
    f.power.register_liquid(water);
    f.power.register_generator(
        wheel,
        GeneratorKind {
            tier: 0,
            width: 1,
            max_output: 4,
            priority: 1,
            fuel: None,
            free: Some(mw_machine::FreeModel::Flow { num: 1, den: 1 }),
        },
    );
    f.machines.register(
        mill,
        MachineKind {
            tier: 1,
            slots: 1,
            width: 1,
            input_cap: 64,
            output_cap: 64,
            tanks_in: vec![],
            tanks_out: vec![],
        },
    );
    let mut world = World::new();
    let base_chunk = ChunkPos::new(100_000_000, 0, -100_000_000);
    world.insert_chunk(base_chunk, Chunk::filled(AIR));
    world.drain_events();
    let _ = (water, wheel, gear_shaft_z, gear_large_z, gear_small_z);
    (reg, world, f)
}

#[test]
fn gear_train_runs_at_64_bit_coords_and_clears_turned_cells_on_fault() {
    let (reg, mut world, mut f) = setup_factory();
    let id = |name| {
        use mw_world::BlockRegistry;
        reg.lookup(name).unwrap()
    };
    let origin = BlockPos::new(100_000_000 * 16 + 4, coord(4), -100_000_000 * 16 + 4);
    let at = |dx, dy, dz| origin.offset([dx, dy, dz]);
    world.set_block(at(0, -1, 0), id("base:water"));
    world.set_block(at(0, 0, 0), id("base:wheel"));
    world.set_block(at(0, 0, 1), id("base:gear_large:z"));
    world.set_block(at(1, 1, 1), id("base:gear_small:z"));
    world.set_block(at(1, 1, 2), id("base:mill"));
    let ev = world.drain_events();
    f.on_events(&world, &ev);

    assert_eq!(f.cables.gear_fault(at(0, 0, 0)), None);
    assert_eq!(f.cables.gear_rpm(at(1, 1, 1)), Some(-32.0));
    let turned = f
        .cables
        .turned_cells(|p| f.power.is_turning(f.plant.grid(), p));
    assert!(turned.contains(&at(1, 1, 2)));

    // 挤齿后整串故障且不再输出转动格。
    world.set_block(at(1, 0, 1), id("base:gear_small:z"));
    let ev = world.drain_events();
    f.on_events(&world, &ev);
    assert_eq!(f.cables.gear_fault(at(0, 0, 0)), Some(GearFault::Crowded));
    let turned = f
        .cables
        .turned_cells(|p| f.power.is_turning(f.plant.grid(), p));
    assert!(!turned.contains(&at(1, 1, 2)));

    // 远处纯旧直传轴（不含 gear_*）不被齿轮网络认领。
    world.set_block(at(4, -1, 0), id("base:water"));
    world.set_block(at(4, 0, 0), id("base:wheel"));
    world.set_block(at(4, 0, 1), id("base:drive_shaft:z"));
    world.set_block(at(4, 0, 2), id("base:mill"));
    let ev = world.drain_events();
    f.on_events(&world, &ev);
    assert_eq!(f.cables.gear_train_at(at(4, 0, 0)), None);
    assert_eq!(f.terminal_node(at(4, 0, 0)), f.terminal_node(at(4, 0, 2)));
}

#[test]
fn mixed_sky_and_terrain_train_stays_consistent() {
    use mw_world::BlockRegistry;
    let (mut reg, mut world, mut f) = setup_factory();
    let sky = reg.register(BlockDef::solid("base:sky_drive", 8)).unwrap();
    let roof = reg.register(BlockDef::solid("base:roof", 9)).unwrap();
    f.cables.register_direct_drive(sky);
    f.power.register_generator(
        sky,
        GeneratorKind {
            tier: 0,
            width: 1,
            max_output: 10,
            priority: 1,
            fuel: None,
            free: Some(mw_machine::FreeModel::Sun),
        },
    );
    let id = |name| reg.lookup(name).unwrap();
    let origin = BlockPos::new(100_000_000 * 16 + 4, coord(4), -100_000_000 * 16 + 4);
    let at = |dx, dy, dz| origin.offset([dx, dy, dz]);
    // 3 台一级机器在 32 RPM 下总需求 768 > 单源 512，需要天空源与水车共同出力。
    world.set_block(at(0, -1, 0), id("base:water"));
    world.set_block(at(0, 0, 0), id("base:wheel"));
    world.set_block(at(0, 0, 1), id("base:gear_large:z"));
    world.set_block(at(1, 1, 1), id("base:gear_small:z"));
    world.set_block(at(2, 1, 1), id("base:gear_small:z"));
    world.set_block(at(2, 2, 1), id("base:gear_small:z"));
    world.set_block(at(1, 1, 2), id("base:mill"));
    world.set_block(at(2, 1, 2), id("base:mill"));
    world.set_block(at(2, 2, 2), id("base:mill"));
    world.set_block(at(0, 0, 2), sky);
    let ev = world.drain_events();
    f.on_events(&world, &ev);

    let sky_idx = f.power.source_at(at(0, 0, 2)).unwrap();
    let wheel_idx = f.power.source_at(at(0, 0, 0)).unwrap();
    let apply_free = |f: &mut Factory, ms: u64| {
        let changes = f.power.free_changes(f.plant.grid(), ms);
        for (i, p) in changes {
            f.plant.grid_mut().set_free_output(i, p);
        }
    };
    // 白天：两源齐活，出力均非零。
    apply_free(&mut f, 300_000);
    assert!(f.plant.grid().free_output(sky_idx) > 0);
    assert!(f.plant.grid().free_output(wheel_idx) > 0);

    // 夜间：天空源归零后水车也被拉停；此时再触发水车地形事件也不得误重启。
    apply_free(&mut f, mw_machine::DAYLIGHT_MS + 1_000);
    assert_eq!(f.plant.grid().free_output(sky_idx), 0);
    assert_eq!(f.plant.grid().free_output(wheel_idx), 0);
    world.set_block(at(-1, -1, 0), id("base:water"));
    let ev = world.drain_events();
    f.on_events(&world, &ev);
    assert_eq!(f.plant.grid().free_output(wheel_idx), 0);

    // 回到白天：天空源与水车同步恢复。
    apply_free(&mut f, 300_000);
    assert!(f.plant.grid().free_output(sky_idx) > 0);
    assert!(f.plant.grid().free_output(wheel_idx) > 0);

    // 水车抽干再补回时，若天空仍开阔无遮挡，天空源应立即恢复。
    world.set_block(at(0, -1, 0), AIR);
    world.set_block(at(-1, -1, 0), AIR);
    let ev = world.drain_events();
    f.on_events(&world, &ev);
    assert_eq!(f.plant.grid().free_output(sky_idx), 0);
    world.set_block(at(0, -1, 0), id("base:water"));
    let ev = world.drain_events();
    f.on_events(&world, &ev);
    assert!(f.plant.grid().free_output(sky_idx) > 0);

    // 加顶遮挡后立即停转。
    world.set_block(at(0, 1, 2), roof);
    let ev = world.drain_events();
    f.on_events(&world, &ev);
    apply_free(&mut f, 300_000);
    assert_eq!(f.plant.grid().free_output(sky_idx), 0);
    assert_eq!(f.plant.grid().free_output(wheel_idx), 0);
}
