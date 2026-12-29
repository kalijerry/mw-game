//! 从世界归集十万格铁甲船，驶出船坞，再经分页存档恢复。
mod common;

use common::{fleet, Shelf, Yard};
use mw_fleet::{Catalog, Controls, Fleet, Heading, Spaces, Stop, MOST};
use mw_world::{BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, World, AIR};

fn dock() -> Yard {
    let mut y = Yard::new();
    y.world = World::new();
    y.registry
        .register(BlockDef::solid("base:steel_hull_welded", 0))
        .unwrap();
    y.catalog = Catalog::read(&y.registry, y.registry.len(), |_| false);
    let water = y.id("base:water");
    for x in -3..3 {
        for z in -5..5 {
            for h in -1..3 {
                let id = if h < 1 { water } else { AIR };
                y.world
                    .insert_chunk(ChunkPos::new(x, h, z), Chunk::filled(id));
            }
        }
    }
    y
}

#[test]
fn launch_drive_freeze_and_reload_an_ironclad() {
    let mut y = dock();
    let core = BlockPos::new(0, 19, 0);
    let [steel, deck, engine, propeller, seat] = [
        "base:steel_hull_welded",
        "base:planks",
        "base:vehicle_engine",
        "base:vehicle_propeller",
        "base:vehicle_core",
    ]
    .map(|s| y.id(s));
    for x in -40..40 {
        for z in -64..64 {
            for h in 10..20 {
                let p = BlockPos::new(x, h, z);
                let block = match (h, z) {
                    _ if p == core => seat,
                    (10, _) => steel,
                    (12, 63) => propeller,
                    (12, 55..=62) => engine,
                    _ => deck,
                };
                y.world.set_block(p, block).unwrap();
            }
        }
    }
    // 远端有一格带不走，整船和世界都必须原封不动。
    let end = BlockPos::new(39, 10, 63);
    let refused = y.fleet.launch(
        &mut y.world,
        &mut y.spaces,
        &y.catalog,
        (core, Heading::North),
        &|p, _| p == end,
    );
    assert!(matches!(refused, Err(Stop::Holds(p)) if p == end));
    assert_eq!(y.world.block_or_air(end), steel);
    assert_eq!(y.world.block_or_air(core), seat);
    assert!(y.spaces.iter().next().is_none());
    let (key, moved) = y
        .fleet
        .launch(
            &mut y.world,
            &mut y.spaces,
            &y.catalog,
            (core, Heading::North),
            &|_, _| false,
        )
        .unwrap();
    assert_eq!(moved.len(), 102_400);
    assert_eq!(y.world.block_or_air(end), AIR);
    assert_eq!(y.world.block_or_air(core), AIR);
    // 试验场没有流体宿主，让海水回填腾出的部分。
    let water = y.id("base:water");
    for x in -40..40 {
        for z in -64..64 {
            for h in 10..16 {
                y.world.set_block(BlockPos::new(x, h, z), water).unwrap();
            }
        }
    }
    let helm = Controls {
        throttle: 1.0,
        manned: true,
        brake: false,
        ..Default::default()
    };
    y.fleet.control(key, helm);
    let start = y.fleet.pose(key).unwrap();
    let edge = y
        .fleet
        .physics_chunks(key)
        .find(|chunk| chunk.z == -5)
        .unwrap();
    let lost = y.world.remove_chunk(edge).unwrap();
    y.run(0.06);
    assert!(y.fleet.status(key).is_none());
    assert_eq!(y.fleet.pose(key), Some(start));
    assert!(y
        .fleet
        .edited(&mut y.spaces, &y.catalog, key, BlockPos::new(0, 0, 0))
        .is_none());
    y.world.insert_chunk(edge, lost);
    let out = y.run(0.60);
    assert!(out.gone.is_empty() && out.split.is_empty() && out.lost.is_empty());
    assert!(y.fleet.status(key).is_some());
    let sailed = y.fleet.pose(key).unwrap();
    eprintln!(
        "102400 格铁甲船从 {:?} 开到 {:?}，速度 {:?}",
        start.at, sailed.at, sailed.velocity
    );
    assert!(sailed.at[2] < start.at[2] - 0.05 && sailed.velocity[2] < -0.1);
    // 放到甲板上方会扩张边界，拆掉孤立的最高一格必须收回。
    let before = y.fleet.bounds(key).unwrap();
    let top = BlockPos::new(1, 1, 0);
    for (block, high) in [(deck, 1), (AIR, 0)] {
        y.spaces.get_mut(key).unwrap().set(top, block).unwrap();
        y.fleet.edited(&mut y.spaces, &y.catalog, key, top).unwrap();
        assert_eq!(y.fleet.bounds(key).unwrap().1[1], high);
    }
    assert_eq!(y.fleet.bounds(key), Some(before));
    let sailed = y.fleet.pose(key).unwrap();
    let blocks = y.spaces.get(key).unwrap().cells();
    assert_eq!(blocks.len(), 102_400);
    y.fleet.write_notes_at(&mut y.spaces, y.ms, "base:main");
    let mut store = Shelf::default();
    let pages = y
        .spaces
        .save(&mut store, &mut Default::default(), &y.registry)
        .unwrap();
    assert!(pages > 1);
    let (mut spaces, _, missing) = Spaces::load(&mut store, &y.registry).unwrap();
    assert!(missing.is_empty());
    assert_eq!(spaces.get(key).unwrap().cells(), blocks);
    let mut restored = fleet();
    assert!(restored
        .restore_in(&spaces, &y.catalog, "base:main")
        .is_empty());
    assert_eq!(restored.pose(key), Some(sailed));
    assert_eq!(restored.controls(key), Some(helm));
    for dt in [0, 20] {
        restored.step(&y.world, &mut spaces, &y.catalog, y.ms + dt);
    }
    assert!(restored.status(key).is_some());
    assert!(restored.pose(key).unwrap().at[2] < sailed.at[2]);
    eprintln!("{pages} 页读回，方块、姿态和驾驶输入一致，复航成功");
}

#[test]
fn gather_limit_is_inclusive_and_atomic() {
    let mut y = dock();
    let deck = y.id("base:planks");
    let core = BlockPos::new(0, 20, 0);
    for x in -32..32 {
        for z in -64..64 {
            for h in 10..26 {
                y.world.set_block(BlockPos::new(x, h, z), deck).unwrap();
            }
        }
    }
    let seat = y.id("base:vehicle_core");
    y.world.set_block(core, seat).unwrap();
    let gathered = Fleet::reach(&y.world, &y.catalog, core, &|_, _| false).unwrap();
    assert_eq!(gathered.len(), MOST);
    let extra = BlockPos::new(0, 26, 0);
    y.world.set_block(extra, deck).unwrap();
    assert_eq!(y.launch(core, Heading::North), Err(Stop::TooMany));
    assert_eq!(y.world.block_or_air(extra), deck);
    assert_eq!(y.world.block_or_air(core), seat);
    assert!(y.spaces.iter().next().is_none());
}

#[test]
fn plate_normals_follow_neighbors_even_with_unordered_and_repeated_cells() {
    let y = dock();
    let steel = y.id("base:steel_hull_welded");
    let deck = y.id("base:planks");
    // 默认条带竖直。沿 x 的三格是舷侧，法线沿 z；沿 z 的三格则相反。
    let p = BlockPos::new(0, 0, 0);
    let row = [
        (p.offset([1, 0, 0]), steel),
        (p, deck),
        (p.offset([-1, 0, 0]), steel),
        (p, steel),
    ];
    for (heading, normal) in [
        (Heading::North, [0, 0, 1]),
        (Heading::South, [0, 0, 1]),
        (Heading::East, [1, 0, 0]),
        (Heading::West, [1, 0, 0]),
    ] {
        let inputs = y.catalog.hull_layout(row.into_iter(), heading);
        assert_eq!(inputs.len(), 3);
        assert!(inputs.windows(2).all(|w| w[0].cell < w[1].cell));
        assert!(inputs.iter().all(|c| c.plate_normal == normal));
    }
    // 单独一块钢板在 x 侧被普通方块遮住，应朝向空着的 z 侧。
    let pair = [(p, steel), (p.offset([1, 0, 0]), deck)];
    let inputs = y.catalog.hull_layout(pair.into_iter(), Heading::North);
    assert_eq!(inputs[0].plate_normal, [0, 0, 1]);
}

#[test]
fn rotated_hollow_hull_needs_all_outer_chunks() {
    let mut y = dock();
    let steel = y.id("base:steel_hull_welded");
    let seat = y.id("base:vehicle_core");
    let mut shell = Vec::new();
    for x in -96..96 {
        for z in -96..96 {
            for h in -28..28 {
                if x == -96 || x == 95 || z == -96 || z == 95 || h == -28 || h == 27 {
                    let b = if (x, h, z) == (0, 27, 0) { seat } else { steel };
                    shell.push((BlockPos::new(x, h, z), b));
                }
            }
        }
    }
    assert_eq!(shell.len(), 114_984);
    assert!(shell.len() <= MOST);
    // 让旧档中已经转到 45 度的船停在区块原点。含两格外沿的水平半宽是 98√2，
    // 即 x、z 各占 -9..=8，y 占 -2..=1。不能只取前 1024 块。
    let turn = mw_motion::Quat::about([0.0, 1.0, 0.0], std::f64::consts::FRAC_PI_4);
    let mut note = mw_save::Writer::new();
    note.str("vehicle").u8(1).u8(Heading::North.code());
    for v in [0.0; 3].into_iter().chain(turn.0).chain([0.0; 6]) {
        note.u64(v.to_bits());
    }
    note.u32(0);
    let key = mw_fleet::SpaceKey(1);
    y.spaces.restore(key, &shell, note.finish());
    assert!(y.fleet.restore(&y.spaces, &y.catalog).is_empty());
    let chunks: std::collections::BTreeSet<_> = y.fleet.physics_chunks(key).collect();
    assert_eq!(chunks.len(), 18 * 4 * 18);
    for x in -9..=8 {
        for z in -9..=8 {
            for h in -2..=1 {
                assert!(chunks.contains(&ChunkPos::new(x, h, z)));
            }
        }
    }
}
