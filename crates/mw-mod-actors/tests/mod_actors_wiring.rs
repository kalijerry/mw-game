//! `mw-mod-actors` 集成接线测试：模块装配、命令回执、边界拒绝、确定性与存读档。

use mw_mod_actors::{
    commit, decode_group, encode_group, entity, execute, whole, ActorEvent, ActorsDomain,
    ActorsModule, ActorsRead, ActorsSnapshot, ActorsStage, ActorsState, ActorsSystem, Intent, Op,
    ACTORS_ID, MANIFEST,
};
use mw_runtime::action::Stage as _;
use mw_runtime::actors_save::{ACTORS_DOMAIN, ACTOR_CLOCK_DOMAIN, ACTOR_NAMES_DOMAIN};
use mw_runtime::{
    coord, ActorPose, ActorSpec, BuildError, ChunkPos, Coord, Domain, Module, ModuleSet, RawCmd,
    Reject, Residency, System, Wake, WorldConfig,
};
use std::collections::BTreeMap;

fn spec(residency: Residency, speed_mm_s: i32) -> ActorSpec {
    ActorSpec {
        half_width_mm: 350,
        height_mm: 900,
        speed_mm_s,
        residency,
    }
}
fn default_kinds() -> Vec<(String, ActorSpec)> {
    vec![
        ("base:cow".into(), spec(Residency::Persistent, 1_500)),
        ("base:moth".into(), spec(Residency::Ephemeral, 900)),
        ("base:mob_slime".into(), spec(Residency::Ephemeral, 1_200)),
        ("base:shot_arrow".into(), spec(Residency::Ephemeral, 0)),
        ("base:shot_ball".into(), spec(Residency::Ephemeral, 0)),
    ]
}
fn new_state(seed: u64) -> ActorsState {
    let owned = default_kinds();
    let refs: Vec<(&str, ActorSpec)> = owned.iter().map(|(n, s)| (n.as_str(), *s)).collect();
    ActorsState::new(seed, &refs).expect("构造生物域状态")
}
fn stage_op(state: &ActorsState, op: Op) -> Result<ActorsStage, Reject> {
    let checked = ActorsDomain::check(state, &Intent::new(op))?;
    assert!(checked.ledger.0.is_empty());
    let mut stage = ActorsStage::default();
    ActorsDomain::apply(state, &mut stage, &checked.plan)?;
    ActorsStage::decode(&stage.encode()).map_err(|_| Reject::Invalid("差量编码往返失败"))
}
fn chunk(x: Coord, z: Coord) -> ChunkPos {
    ChunkPos { x, y: 0, z }
}
fn spawn(kind: &str, pos_mm: [Coord; 3]) -> Op {
    Op::Spawn {
        kind: kind.into(),
        pos_mm,
    }
}
fn pose(pos_mm: [Coord; 3], vel_mm_s: [i32; 3], yaw_mdeg: i32) -> ActorPose {
    ActorPose {
        pos_mm,
        vel_mm_s,
        yaw_mdeg,
    }
}

#[test]
fn manifest_and_module_build_world_and_reject_invalid_kinds() {
    assert_eq!(MANIFEST.id, "actors");
    assert_eq!(MANIFEST.domains, &[ACTORS_ID]);
    assert_eq!(MANIFEST.namespaces, &["actors"]);
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());

    let module = ActorsModule::new(42, default_kinds());
    assert_eq!(module.id(), ACTORS_ID);

    let mut mods = ModuleSet::new();
    mods.add(module);
    let mut world = mods.build(WorldConfig::default()).expect("装配世界");

    let pos = [coord(1_000), coord(0), coord(-2_000)];
    let st = stage_op(&new_state(42), spawn("base:cow", pos)).expect("暂存生成");
    let receipt = world
        .submit(RawCmd {
            player: 1,
            op: 1,
            expected_revision: 0,
            target: ACTORS_ID.into(),
            payload: st.encode(),
        })
        .expect("提交命令");
    assert_eq!(receipt.output, 1_u64.to_le_bytes());

    let report = world.step().expect("推进一刻");
    assert!(report.systems_run > 0);
    let (_, snap) = world
        .snapshot_of::<ActorsSnapshot>(ACTORS_ID)
        .expect("读取快照");
    assert_eq!((snap.rev, snap.actors.len()), (1, 1));
    assert_eq!(snap.actors[0].pos_mm, pos);

    let dup = ("base:cow".into(), spec(Residency::Persistent, 1_000));
    let mut bad_mods = ModuleSet::new();
    bad_mods.add(ActorsModule::new(1, vec![dup.clone(), dup]));
    assert!(matches!(
        bad_mods.build(WorldConfig::default()),
        Err(BuildError::Invalid(_))
    ));
}

#[test]
fn domain_check_pin_scoping_and_stale_revision_rejection() {
    let mut s = new_state(7);
    let op_spawn = spawn("base:cow", [0; 3]);
    let checked = ActorsDomain::check(&s, &Intent::new(op_spawn.clone())).expect("核对生成");
    assert_eq!(checked.reads[0].scope, whole());
    assert_eq!(
        (checked.writes[0].scope, checked.writes[0].rev),
        (whole(), 0)
    );

    let st = stage_op(&s, op_spawn).expect("暂存生成");
    commit(&mut s, st);
    assert_eq!((s.rev(), s.entity_rev(0)), (1, 1));

    let set_pose = Op::SetPose {
        id: 0,
        pose: pose([coord(500), 0, coord(500)], [0; 3], 90_000),
    };
    let cp = ActorsDomain::check(&s, &Intent::new(set_pose)).expect("核对位姿");
    assert_eq!((cp.writes[0].scope, cp.writes[0].rev), (entity(0), 1));

    let stale_entity = Intent {
        op: Op::Despawn { id: 0 },
        expect_rev: Some(0),
    };
    assert_eq!(
        ActorsDomain::check(&s, &stale_entity).unwrap_err(),
        Reject::Stale {
            scope: entity(0),
            expected: 0,
            actual: 1,
        }
    );

    let stale_whole = Intent {
        op: Op::Resume { clock_ms: 500 },
        expect_rev: Some(0),
    };
    assert_eq!(
        ActorsDomain::check(&s, &stale_whole).unwrap_err(),
        Reject::Stale {
            scope: whole(),
            expected: 0,
            actual: 1,
        }
    );
}

#[test]
fn execute_matches_staged_commit_and_keeps_state_on_reject() {
    let mut staged = new_state(11);
    let mut direct = new_state(11);
    let ops = [
        Op::SpawnWith {
            kind: "base:cow".into(),
            pos_mm: [coord(100), 0, coord(200)],
            residency: Residency::Ephemeral,
        },
        Op::SetNextTurn {
            id: 0,
            next_turn_ms: u64::MAX,
        },
        Op::SetPose {
            id: 0,
            pose: pose([coord(300), 0, coord(400)], [0; 3], 180_000),
        },
        Op::Resume { clock_ms: 1_500 },
        Op::Advance {
            until_ms: 2_000,
            loaded_regions: vec![chunk(0, 0)],
            sim_regions: Some(vec![chunk(0, 0)]),
        },
        Op::Despawn { id: 0 },
    ];
    for op in ops {
        let st = stage_op(&staged, op.clone()).expect("暂存");
        commit(&mut staged, st);
        let staged_evs = staged.take_events();
        let direct_evs = execute(&mut direct, &Intent::new(op)).expect("原地执行");
        assert_eq!(direct_evs, staged_evs);
        assert_eq!(direct.pending_events(), 0);
        assert_eq!(
            (direct.rev(), direct.entity_rev(0)),
            (staged.rev(), staged.entity_rev(0))
        );
        assert_eq!(
            (direct.clock_ms(), direct.book()),
            (staged.clock_ms(), staged.book())
        );
    }

    let (rev_before, clock_before) = (direct.rev(), direct.clock_ms());
    let back = Op::Advance {
        until_ms: clock_before - 1,
        loaded_regions: vec![],
        sim_regions: None,
    };
    assert_eq!(
        execute(&mut direct, &Intent::new(back)),
        Err(Reject::Invalid("推进目标早于当前时刻"))
    );
    assert_eq!(
        execute(&mut direct, &Intent::new(Op::Despawn { id: 99 })),
        Err(Reject::Missing)
    );
    assert_eq!(
        (direct.rev(), direct.clock_ms()),
        (rev_before, clock_before)
    );
}

#[test]
fn held_velocity_kinds_are_not_double_integrated_on_advance() {
    let mut s = new_state(19);
    let held_kinds = ["base:mob_slime", "base:shot_arrow", "base:shot_ball"];
    for (idx, kind) in held_kinds.iter().enumerate() {
        let pos = [coord(idx as i32 * 2_000), 0, 0];
        let evs = execute(&mut s, &Intent::new(spawn(kind, pos))).expect("生成");
        let id = evs[0].id();
        let p = pose(pos, [500, -100, 300], 45_000);
        execute(&mut s, &Intent::new(Op::SetPose { id, pose: p })).expect("设速度");
        let pause = Op::SetNextTurn {
            id,
            next_turn_ms: u64::MAX,
        };
        execute(&mut s, &Intent::new(pause)).expect("暂停游走");
    }

    let adv = Op::Advance {
        until_ms: 5_000,
        loaded_regions: vec![chunk(0, 0)],
        sim_regions: None,
    };
    execute(&mut s, &Intent::new(adv)).expect("推进");
    assert_eq!(s.clock_ms(), 5_000);
    for (idx, _) in held_kinds.iter().enumerate() {
        let rec = s.book().get(idx as u64).expect("实体仍在");
        let expected = pose([coord(idx as i32 * 2_000), 0, 0], [500, -100, 300], 45_000);
        assert_eq!(rec.pose, expected);
    }
}

#[test]
fn save_restore_and_system_boundaries_with_far_coords() {
    let far_base: Coord = if std::mem::size_of::<Coord>() > 4 {
        Coord::try_from(99_900_000_000_000_i64).expect("64 位坐标")
    } else {
        coord(1_000_000_000)
    };
    let mut s = new_state(23);
    let pos = [far_base, coord(64_000), -far_base];
    execute(&mut s, &Intent::new(spawn("base:cow", pos))).expect("远端生成");
    execute(&mut s, &Intent::new(Op::Resume { clock_ms: 4_321 })).expect("抬时钟");

    let group: BTreeMap<&str, Vec<u8>> = encode_group(&s).into_iter().collect();
    let decoded = decode_group(&new_state(23), |k| group.get(k).cloned()).expect("成组读档");
    assert_eq!((decoded.book(), decoded.clock_ms()), (s.book(), 4_321));

    let defaulted = decode_group(&new_state(23), |_| None).expect("缺域默认");
    assert_eq!(defaulted.clock_ms(), 0);
    assert!(defaulted.book().is_empty());

    let mut bad_clock = group.clone();
    bad_clock.insert(ACTOR_CLOCK_DOMAIN, vec![2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert!(decode_group(&new_state(23), |k| bad_clock.get(k).cloned()).is_err());

    let mut bad_actors = group;
    bad_actors.insert(ACTORS_DOMAIN, vec![0xFF]);
    bad_actors.remove(ACTOR_NAMES_DOMAIN);
    assert!(decode_group(&new_state(23), |k| bad_actors.get(k).cloned()).is_err());

    let mut sys = ActorsSystem::new(new_state(23));
    assert!(sys
        .command_as(1, 0, &ActorsStage::default().encode())
        .is_err());
    assert!(sys.command_as(1, 0, &[0xFF, 0x01]).is_err());
    assert_eq!(sys.snapshot().rev, 0);

    let st = stage_op(sys.state(), spawn("base:cow", pos)).expect("暂存");
    assert_eq!(
        sys.command_as(1, 10, &st.encode()).expect("系统提交"),
        1_u64.to_le_bytes()
    );
    assert_eq!(sys.wake_after_command(10), Some(Wake::EveryTick));
    assert!(matches!(
        sys.state_mut().take_events().as_slice(),
        [ActorEvent::Spawned { id: 0, pos_mm, .. }] if *pos_mm == pos
    ));

    let saved = sys.save();
    assert!(sys.restore(sys.version() + 1, &saved).is_err());
    let restored = sys.restore(sys.version(), &saved).expect("系统恢复");
    assert_eq!(restored.snapshot().actors, sys.snapshot().actors);
}
