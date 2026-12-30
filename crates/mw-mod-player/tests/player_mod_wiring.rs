//! 玩家模组接线集成测试：状态/移动/交互联动、编解码拒收、步长确定性与远坐标隔离。

mod common;
use common::{intent, inv, pose, stack, total};
use mw_items::{ItemRegistry, ItemStack, PlayerProgress};
use mw_mod_player::*;
use mw_runtime::action::Stage as _;
use mw_runtime::{Coord, Domain, ModuleSet, Reader, Reason, ResKey, System, WorldConfig, Writer};
use std::sync::Arc;

const FAR_A: [Coord; 3] = [1_000_000_000_006, 20, -2_000_000_000_000];
const FAR_B: [Coord; 3] = [-1_500_000_000_005, -64, 3_000_000_000_007];
const GEAR: &str = r#"{"items":[{"key":"log","name":"原木","category":"block","max_stack":64},{"key":"stone","name":"石头","category":"block","max_stack":64},{"key":"pick","name":"镐","category":"tool","max_stack":1,"tool":{"kind":"pickaxe","tier":1,"speed_pct":100,"max_durability":3}},{"key":"helm","name":"铁头盔","category":"tool","max_stack":1,"armor":{"slot":"head","defense":2,"toughness":1,"max_durability":10}}]}"#;

fn reg() -> Arc<ItemRegistry> {
    Arc::new(ItemRegistry::from_json(GEAR).unwrap())
}
fn state(ids: &[u64]) -> PlayersState {
    let mut st = PlayersState::new(reg());
    for &p in ids {
        st.insert(p, PlayerCore::new(pose()), 0);
    }
    st
}
fn stage_for(st: &PlayersState, p: u64, ops: &[Op]) -> PlayerStage {
    let mut stage = PlayerStage::default();
    for op in ops {
        let c = PlayerDomain::check(st, &intent(p, op.clone())).unwrap();
        PlayerDomain::apply(st, &mut stage, &c.plan).unwrap();
    }
    stage
}
fn run(st: &mut PlayersState, p: u64, op: Op, ms: u64) -> Result<mw_runtime::Ledger, String> {
    let (c, mut s) = (
        PlayerDomain::check(st, &intent(p, op)),
        PlayerStage::default(),
    );
    let c = c.map_err(|e| format!("{e:?}"))?;
    PlayerDomain::apply(st, &mut s, &c.plan).map_err(|e| format!("{e:?}"))?;
    commit(st, s, ms);
    Ok(c.ledger)
}
fn wf(w: &mut Writer, p: [f64; 3]) {
    for v in p {
        w.u64(v.to_bits());
    }
}
fn raw_state(mode: u8, rp_tag: u8, pos: [f64; 3], ids: &[u64]) -> Vec<u8> {
    let mut w = Writer::new();
    w.u32(ids.len() as u32);
    for &id in ids {
        w.u64(id).u64(1).u64(0).u8(mode);
        wf(&mut w, pos);
        w.u32(0).u32(0).u8(rp_tag);
        if rp_tag == 1 {
            wf(&mut w, pos);
            w.u8(0);
        }
        w.u32(0).u32(0).u8(0);
        for _ in 0..7 {
            w.u32(0);
        }
    }
    w.finish()
}
fn pbytes(pos: [f64; 3], yaw: f32, pitch: f32) -> Pose {
    Pose { pos, yaw, pitch }
}

#[test]
fn mode_pose_respawn_and_equipment_interaction_wiring() {
    let modes = [
        (Mode::Survival, 0, "survival", false),
        (Mode::Creative, 1, "creative", true),
        (Mode::Adventure, 2, "adventure", false),
        (Mode::Spectator, 3, "spectator", true),
    ];
    for (mode, code, label, can_fly) in modes {
        assert_eq!((mode.code(), Mode::from_code(code)), (code, Some(mode)));
        assert_eq!((mode.word(), mode.has_flight()), (label, can_fly));
    }
    assert!(Mode::from_code(4).is_none() && Mode::Creative.is_creative());
    assert!(Mode::Adventure.is_adventure() && Mode::Spectator.is_spectator());
    let mut st = state(&[1, 2]);
    let p = pbytes([12.5, 80.0, -4.25], 1.5, std::f32::consts::FRAC_PI_2);
    let bed = Some([12, 79, -4]);
    let ops = [
        Op::SwitchMode(Mode::Adventure),
        Op::SetPose(p),
        Op::BindRespawn { pos: p.pos, bed },
        Op::Give {
            key: ResKey::plain("pick"),
            count: 1,
        },
        Op::Give {
            key: ResKey::plain("log"),
            count: 4,
        },
        Op::EquipArmor {
            key: ResKey::plain("helm"),
        },
        inv(InvKind::SwapHands, 1, 0, 0),
        inv(InvKind::Select, 0, 0, 0),
        Op::AwardXp {
            amount: xp_for_level(3) + 2,
        },
    ];
    ops.into_iter().for_each(|op| {
        run(&mut st, 1, op, 250).unwrap();
    });
    let wear = run(&mut st, 1, Op::WearHeld { amount: 2 }, 300).unwrap();
    assert_eq!(wear.check_conservation(&[Reason::ToolWear]), Ok(()));
    run(&mut st, 1, Op::DamageArmor { raw_damage: 20 }, 350).unwrap();
    let c = st.core(1).unwrap();
    assert_eq!((c.mode, c.pose, c.inv.selected), (Mode::Adventure, p, 0));
    assert_eq!(c.inv.off.get(0).map(|s| s.count), Some(4));
    let helm = c.inv.armor.get(0).unwrap();
    assert_eq!(st.registry().armor_durability(helm), Some((5, 10)));
    assert_eq!(level_from_xp(c.progress.xp), 3);
    let ratio = level_progress_ratio(c.progress.xp);
    assert!((ratio - 2.0 / xp_to_next_level(3) as f32).abs() < 1e-6);
    run(&mut st, 1, Op::SwitchMode(Mode::Spectator), 400).unwrap();
    run(&mut st, 1, Op::DamageArmor { raw_damage: 20 }, 450).unwrap();
    assert_eq!(st.core(1).unwrap().inv.armor.get(0), None);
    let inf = pbytes([f64::INFINITY, 0.0, 0.0], 0.0, 0.0);
    assert!(run(&mut st, 1, Op::SetPose(inf), 500).is_err());
    assert_eq!(st.rev(2), 1);
}

#[test]
fn state_and_stage_codec_rejects_corrupt_truncated_and_invalid_payloads() {
    let mut st = state(&[1, 2]);
    let mut core = st.remove(1).unwrap();
    let stone: ItemStack = stack(&reg(), "stone", 7);
    core.inv.bound.set(0, Some(stone));
    core.progress = PlayerProgress {
        xp: 42,
        total_xp_earned: 50,
        ench_nonce: 3,
    };
    st.insert(1, core, 10);
    let sys = PlayerSystem::with_state(st.clone());
    let saved = sys.save();
    let back = sys.restore(2, &saved).unwrap();
    assert_eq!((sys.version(), back.save() == saved), (2, true));
    let b = back.state().core(1).unwrap().inv.bound.get(0);
    assert_eq!(b.map(|s| s.count), Some(7));
    assert!(sys.restore(0, &saved).is_err() && sys.restore(99, &saved).is_err());
    for cut in [0, 2, 10, saved.len() / 2, saved.len() - 1] {
        assert!(sys.restore(2, &saved[..cut]).is_err());
    }
    let mut extra = saved.clone();
    extra.push(0xaa);
    let mut bad_tail = raw_state(0, 0, [0.0; 3], &[1]);
    bad_tail.extend_from_slice(&Writer::new().str("NOPE").u32(0).finish());
    let mut dup_tail = raw_state(0, 0, [0.0; 3], &[1, 2]);
    let mut tw = Writer::new();
    tw.str("MWPG").u32(2);
    for id in [2, 1] {
        tw.u64(id).u64(1).u64(1).u64(0);
    }
    dup_tail.extend_from_slice(&tw.finish());
    for bad in [
        extra,
        raw_state(4, 0, [0.0; 3], &[1]),
        raw_state(0, 2, [0.0; 3], &[1]),
        raw_state(0, 0, [0.0; 3], &[1, 1]),
        raw_state(0, 0, [f64::NAN, 0.0, 0.0], &[1]),
        bad_tail,
        dup_tail,
    ] {
        assert!(sys.restore(2, &bad).is_err());
    }
    let ops = [Op::SwitchMode(Mode::Creative), inv(InvKind::Lock, 1, 0, 0)];
    let stage = stage_for(&st, 1, &ops);
    let enc = stage.encode();
    for cut in [0, 3, enc.len() - 1] {
        assert!(PlayerStage::decode(&enc[..cut]).is_err());
    }
    let mut bad_mode = enc.clone();
    bad_mode[12] = 0xfe;
    let mut trailing = enc;
    trailing.push(1);
    let (mut ba, mut ul) = (Writer::new(), Writer::new());
    ba.u32(1).u64(1).u8(0xff).u8(0).u8(0).u32(1).u8(9).u32(0);
    ba.u8(0).u8(0).u8(0).u8(0).u8(0);
    ul.u32(1).u64(1).u8(0xff).u8(0).u8(0).u32(0).u8(0).u8(0);
    ul.u8(1).u32(2).u32(5).u32(5).u8(0);
    for p in [bad_mode, trailing, ba.finish(), ul.finish()] {
        assert!(PlayerStage::decode(&p).is_err());
    }
    let mut cmd_sys = PlayerSystem::with_state(state(&[1]));
    let ghost = stage_for(&state(&[9]), 9, &[Op::SwitchMode(Mode::Creative)]);
    assert!(cmd_sys.command_as(1, 50, &ghost.encode()).is_err());
    let receipt = cmd_sys.command_as(1, 50, &stage.encode()).unwrap();
    let mut r = Reader::new(&receipt);
    let got = (r.u32().unwrap(), r.u64().unwrap(), r.u64().unwrap());
    assert_eq!(got, (1, 1, 2));
}

#[test]
fn step_schedule_and_world_tick_determinism() {
    assert_eq!(
        (MANIFEST.id, MANIFEST.domains),
        ("player", [PLAYER_ID].as_slice())
    );
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());
    let build = |tick_ms, threads| {
        let mut set = ModuleSet::new();
        set.add(PlayerModule::new(reg()));
        let seed = 7;
        set.build(WorldConfig {
            seed,
            tick_ms,
            threads,
        })
        .unwrap()
    };
    let (mut fast, mut slow) = (build(20, 1), build(100, 2));
    for _ in 0..50 {
        fast.step().unwrap();
    }
    for _ in 0..10 {
        slow.step().unwrap();
    }
    fn snap(w: &mw_runtime::World) -> &PlayersSnapshot {
        w.snapshot_of::<PlayersSnapshot>(PLAYER_ID).unwrap().1
    }
    assert_eq!(snap(&fast), snap(&slow));
    let seq = |steps: &[u64]| {
        let mut st = state(&[1]);
        let key = ResKey::plain("log");
        let ops = [
            Op::Give { key, count: 16 },
            Op::SwitchMode(Mode::Creative),
            Op::SetPose(pbytes([3.5, 65.0, -7.5], 0.5, -0.2)),
            Op::AwardXp { amount: 25 },
        ];
        for (op, &ms) in ops.iter().zip(steps.iter()) {
            let s = stage_for(&st, 1, std::slice::from_ref(op));
            commit(&mut st, PlayerStage::decode(&s.encode()).unwrap(), ms);
        }
        let rev_before = st.rev(1);
        let replay = stage_for(&st, 1, &ops[1..3]);
        assert!(replay.is_empty());
        commit(&mut st, replay, 2_000);
        assert_eq!((st.rev(1), st.updated_ms(1)), (rev_before, Some(1_000)));
        st
    };
    let (a, b) = (seq(&[20, 40, 60, 1_000]), seq(&[100, 200, 300, 1_000]));
    let save_eq =
        PlayerSystem::with_state(a.clone()).save() == PlayerSystem::with_state(b.clone()).save();
    assert!(save_eq && total(&a, 1, "log") == 16 && a.core(1) == b.core(1));
}

#[test]
fn far_coord_respawn_and_pose_isolation() {
    let mut st = state(&[1, 2]);
    let mk = |c: [Coord; 3], y, p| {
        let pos = [c[0] as f64 + 0.5, c[1] as f64 + 1.0, c[2] as f64 + 0.5];
        pbytes(pos, y, p)
    };
    let (pa, pb) = (mk(FAR_A, 0.1, -0.1), mk(FAR_B, -0.4, 0.3));
    for (id, p, bed) in [(1, pa, FAR_A), (2, pb, FAR_B)] {
        let rp = Op::BindRespawn {
            pos: p.pos,
            bed: Some(bed),
        };
        let s = stage_for(&st, id, &[Op::SetPose(p), rp]);
        commit(&mut st, PlayerStage::decode(&s.encode()).unwrap(), 10);
    }
    let p2_before = (st.core(2).unwrap().clone(), st.rev(2));
    let extreme = [Coord::MAX, 0, Coord::MIN];
    let op = Op::BindRespawn {
        pos: pa.pos,
        bed: Some(extreme),
    };
    run(&mut st, 1, op, 20).unwrap();
    let sys = PlayerSystem::with_state(st);
    let back = sys.restore(2, &sys.save()).unwrap();
    let c1 = back.state().core(1).unwrap();
    let c2 = back.state().core(2).unwrap();
    assert_eq!(c1.respawn.unwrap().bed, Some(extreme));
    assert_eq!(
        c2.respawn,
        Some(Respawn {
            pos: pb.pos,
            bed: Some(FAR_B)
        })
    );
    assert_eq!((c2.clone(), back.state().rev(2)), p2_before);
}
