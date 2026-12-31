//! `mw-structure` 接线集成测试：覆盖蓝图注册与拒收、空间索引、增量按格重算、
//! 布局重复偏移、事件流转、批处理顺序无关性以及 64 位远坐标 `Coord` 边界。

use mw_structure::{check, Blueprint, Check, Facing, PortKind, StructureEvent, Structures};
use mw_world::{
    from_i64, BlockDef, BlockId, BlockPos, Chunk, ChunkPos, Coord, Registry, World, WorldEvent, AIR,
};

const RIG_JSON: &str = r#"{
    "id": "rig_core",
    "controllers": ["base:ctl"],
    "cells": [
        {"at": [18, 0, 0], "blocks": ["base:shell"]},
        {"at": [18, 0, 0], "blocks": ["base:shell", "?base:missing_trim"]},
        {"at": [0, 0, -1], "blocks": ["base:shell"]},
        {"at": [1, 1, 0], "blocks": ["base:shell"], "optional": true},
        {"at": [2, 0, 0], "blocks": ["base:port"], "port": "power", "optional": true, "index": 1}
    ]
}"#;

/// 返回注册表与 `[ctl, ctl_lit, alt_ctl, shell, shell_ready, port, filler]`。
fn rig() -> (Registry, [BlockId; 7], Blueprint) {
    let mut reg = Registry::new();
    let names = [
        "ctl",
        "ctl_lit",
        "alt_ctl",
        "shell",
        "shell_ready",
        "port",
        "filler",
    ];
    let ids = std::array::from_fn(|i| {
        reg.register(BlockDef::solid(
            &format!("base:{}", names[i]),
            (i + 1) as u32,
        ))
        .unwrap()
    });
    let bp = Blueprint::from_json(RIG_JSON, &reg).unwrap();
    (reg, ids, bp)
}

fn load_around(world: &mut World, origin: BlockPos) {
    let b = origin.chunk();
    for dx in -2..=2 {
        for dz in -2..=2 {
            world.insert_chunk(ChunkPos::new(b.x + dx, b.y, b.z + dz), Chunk::filled(AIR));
        }
    }
    world.drain_events();
}

fn new_inc(bp: &Blueprint) -> Structures {
    let mut s = Structures::default();
    s.set_incremental_threshold(0);
    s.add_blueprint(bp.clone());
    s
}

fn flush(s: &mut Structures, world: &mut World) -> Vec<StructureEvent> {
    let evs = world.drain_events();
    s.on_events(world, &evs)
}

#[test]
fn blueprint_registration_rejects_invalid_and_indexes_shared_controller() {
    let (reg, [ctl, ctl_lit, alt_ctl, shell, _, _, _], primary) = rig();
    let missing = r#"{"id":"bad","controllers":["base:nope"],"cells":[]}"#;
    assert!(Blueprint::from_json(missing, &reg)
        .unwrap_err()
        .to_string()
        .contains("unknown block base:nope"));

    let bad_scope = r#"{"id":"bad_scope","controllers":["base:ctl"],"cells":[],
        "telescope":{"step":[1,0,0],"cells":[],"tail":[],"min":4,"max":2}}"#;
    assert!(Blueprint::from_json(bad_scope, &reg)
        .unwrap_err()
        .to_string()
        .contains("min > max"));

    let sec_json = r#"{"id":"secondary","controllers":["base:ctl","base:alt_ctl"],
        "cells":[{"at":[0,1,0],"blocks":["base:shell"]}]}"#;
    let secondary = Blueprint::from_json(sec_json, &reg).unwrap();

    assert!(primary.controllers.contains(&ctl) && primary.controllers.contains(&ctl_lit));
    assert_eq!(primary.reach(), 18);
    let nb = primary.bounds(Facing::North);
    let eb = primary.bounds(Facing::East);
    assert_eq!((nb.min, nb.max), ([0, 0, -1], [18, 1, 0]));
    assert_eq!((eb.min, eb.max), ([0, 0, 0], [1, 1, 18]));

    let mut s = Structures::default();
    assert_eq!(s.add_blueprint(primary), 0);
    assert_eq!(s.add_blueprint(secondary), 1);
    assert!(s.is_controller(ctl) && s.is_controller(ctl_lit) && s.is_controller(alt_ctl));
    assert!(!s.is_controller(shell));
    // 后注册蓝图若共用控制器方块，索引保留先注册者。
    assert_eq!(s.blueprint_by(ctl).unwrap().id, "rig_core");
    assert_eq!(s.blueprint_by(alt_ctl).unwrap().id, "secondary");
    assert_eq!(s.blueprint(0).unwrap().id, "rig_core");
}

#[test]
fn incremental_local_change_and_optional_port_reshaped_events() {
    let (_, [ctl, ctl_lit, _, shell, shell_ready, port, filler], bp) = rig();
    let mut s = new_inc(&bp);
    let mut world = World::new();
    let home = BlockPos::new(0, 0, 0);
    load_around(&mut world, home);

    world.set_block(home, ctl);
    let ev = flush(&mut s, &mut world);
    assert!(
        matches!(ev.as_slice(), [StructureEvent::Broken { controller, .. }] if *controller == home)
    );
    assert_eq!((s.tracked_count(), s.formed_count()), (1, 0));
    assert!(s.plan(home).unwrap().iter().any(|c| !c.ok));

    // 可选外壳放入非允许方块仍可成形，但不纳入 Formed::cells。
    world.set_block(home.offset([1, 1, 0]), filler);
    world.set_block(home.offset([18, 0, 0]), shell_ready);
    world.set_block(home.offset([0, 0, -1]), shell);
    let ev = flush(&mut s, &mut world);
    let [StructureEvent::Formed { formed, .. }] = ev.as_slice() else {
        panic!("应触发 Formed，实际为 {ev:?}");
    };
    assert_eq!(formed.facing, Facing::North);
    assert!(formed.ports.is_empty());
    assert!(!formed.cells.contains(&home.offset([1, 1, 0])));
    assert_eq!((s.formed_count(), s.plan(home)), (1, None));
    assert_eq!(s.state(home), Some(&check(&bp, home, &world)));

    // 切换控制器发光变体仍保持成形且不发送重复事件。
    world.set_block(home, ctl_lit);
    assert!(flush(&mut s, &mut world).is_empty());
    assert_eq!(s.formed_count(), 1);

    // 填充与清空可选端口应分别触发 Changed，并同步 port_slots。
    let port_pos = home.offset([2, 0, 0]);
    world.set_block(port_pos, port);
    let ev = flush(&mut s, &mut world);
    assert!(matches!(
        ev.as_slice(),
        [StructureEvent::Changed { formed, .. }] if formed.ports == vec![(port_pos, PortKind::Power)]
    ));
    assert_eq!(
        bp.port_slots(home, Facing::North, 0, &world),
        vec![(port_pos, PortKind::Power, 1)]
    );

    world.set_block(port_pos, AIR);
    let ev = flush(&mut s, &mut world);
    assert!(matches!(
        ev.as_slice(),
        [StructureEvent::Changed { formed, .. }] if formed.ports.is_empty()
    ));

    // 移除控制器后发出 Removed 并摘除索引，后续改动不再触发事件。
    world.set_block(home, filler);
    let ev = flush(&mut s, &mut world);
    assert_eq!(ev, vec![StructureEvent::Removed { controller: home }]);
    assert_eq!((s.tracked_count(), s.formed_count()), (0, 0));
    world.set_block(home.offset([18, 0, 0]), AIR);
    assert!(flush(&mut s, &mut world).is_empty());
}

#[test]
fn deferred_chunk_and_unloaded_invalidation_path() {
    let (_, [ctl, _, _, shell, _, _, _], bp) = rig();
    let mut s = new_inc(&bp);
    let mut world = World::new();
    let home = BlockPos::new(1, 0, 2);
    load_around(&mut world, home);

    let arm = home.offset([18, 0, 0]);
    world.set_block(home, ctl);
    world.set_block(arm, shell);
    world.set_block(home.offset([0, 0, -1]), shell);
    let ev = flush(&mut s, &mut world);
    assert!(matches!(ev.as_slice(), [StructureEvent::Formed { .. }]));

    s.defer_chunk(ChunkPos::new(50, 0, 50));
    let saved = world.remove_chunk(arm.chunk()).unwrap();
    world.drain_events();
    s.on_chunk_unloaded(&world, arm.chunk());
    assert!(s.remembers(arm.chunk()));
    assert_eq!(s.formed_count(), 1);

    // 区块离线期间收到矛盾方块变更，应通过记忆与 missing_near 转为 Broken。
    let ev = s.on_events(
        &world,
        &[WorldEvent::BlockChanged {
            pos: arm,
            old: shell,
            new: AIR,
        }],
    );
    assert!(
        matches!(ev.as_slice(), [StructureEvent::Broken { controller, .. }] if *controller == home)
    );
    assert_eq!(s.formed_count(), 0);
    assert!(s
        .plan(home)
        .unwrap()
        .iter()
        .any(|c| c.pos == arm && !c.ok && c.found == Some(AIR)));

    // 重新载入后恢复成形并清除记忆。
    world.insert_chunk(arm.chunk(), saved);
    let ev = s.on_chunks_loaded(&world, &[arm.chunk()]);
    assert!(!s.remembers(arm.chunk()));
    assert!(
        matches!(ev.as_slice(), [StructureEvent::Formed { controller, .. }] if *controller == home)
    );
    assert_eq!(s.formed_count(), 1);
}

#[test]
fn batch_event_order_independence_and_non_block_events() {
    let (_, [ctl, _, _, shell, shell_ready, _, _], bp) = rig();
    let origins = [BlockPos::new(0, 0, 0), BlockPos::new(3, 0, 1)];
    let mut world = World::new();
    load_around(&mut world, origins[0]);

    for &o in &origins {
        world.set_block(o, ctl);
        world.set_block(o.offset([18, 0, 0]), shell);
        world.set_block(o.offset([0, 0, -1]), shell);
    }
    let mut batch = world.drain_events();
    batch.push(WorldEvent::ChunkLoaded(ChunkPos::new(9, 0, 9)));
    batch.push(WorldEvent::ChunkUnloaded(ChunkPos::new(9, 0, 9)));
    let mut rev_batch = batch.clone();
    rev_batch.reverse();

    let (mut fwd, mut rev) = (new_inc(&bp), new_inc(&bp));
    fwd.on_events(&world, &batch);
    rev.on_events(&world, &rev_batch);

    assert_eq!((fwd.tracked_count(), fwd.formed_count()), (2, 2));
    assert!(fwd.controllers().eq(rev.controllers()));
    assert!(fwd.shapes().eq(rev.shapes()));
    for &o in &origins {
        assert_eq!(fwd.state(o), rev.state(o));
    }

    // 同一批次修改多个格子时，每个受影响结构仅重算一次（两座重叠结构合计 2 次，而非按事件数计）。
    let before = fwd.checks_run();
    let multi = [[18, 0, 0], [0, 0, -1], [2, 0, 0]].map(|d| WorldEvent::BlockChanged {
        pos: origins[0].offset(d),
        old: shell,
        new: shell_ready,
    });
    fwd.on_events(&world, &multi);
    assert_eq!(fwd.checks_run() - before, 2);
}

#[test]
fn far_coord_64bit_boundary_incremental_parity() {
    let (_, [ctl, _, _, shell, shell_ready, port, filler], bp) = rig();
    let offsets: Vec<Coord> = [0, (1 << 32) + 15, -((1 << 32) + 15), 99_900_000_000]
        .into_iter()
        .filter_map(from_i64)
        .collect();
    assert!(offsets.len() >= 3);

    for off in offsets {
        let home = BlockPos::new(off, 0, -off);
        let mut world = World::new();
        load_around(&mut world, home);
        let mut inc = new_inc(&bp);
        let mut full = Structures::default();
        full.set_incremental_threshold(usize::MAX);
        full.add_blueprint(bp.clone());

        let steps = [
            (home, ctl),
            (home.offset([0, 0, -1]), shell),
            (home.offset([18, 0, 0]), shell),
            (home.offset([2, 0, 0]), port),
            (home.offset([18, 0, 0]), AIR),
            (home.offset([18, 0, 0]), shell_ready),
            (home, filler),
        ];
        for (pos, block) in steps {
            world.set_block(pos, block);
            let evs = world.drain_events();
            assert_eq!(inc.on_events(&world, &evs), full.on_events(&world, &evs));
            assert_eq!(inc.state(home), full.state(home));
            assert_eq!(inc.plan(home), full.plan(home));
            if let Some(Check::Formed(f)) = inc.state(home) {
                let want: Vec<_> = f.ports.iter().map(|&(p, k)| (p, k, 1)).collect();
                assert_eq!(bp.port_slots(home, f.facing, f.segments, &world), want);
            }
        }
    }
}
