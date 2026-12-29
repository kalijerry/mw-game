//! 编码往返、提交确定性与经世界接线。

mod common;
use common::*;
use mw_items::ItemStack;
use mw_mod_player::*;
use mw_runtime::action::Stage as _;
use mw_runtime::{Domain, ModuleSet, RawCmd, ResKey, System, WorldConfig};

fn key(k: &str) -> ResKey {
    ResKey::plain(k)
}

fn busy_state() -> PlayersState {
    let mut st = state_with(&[1, 2]);
    let r = st.registry_arc();
    let tagged = r.with_entry(stack(&r, "stone", 5), "tag", Some(vec![1, 2]));
    run(
        &mut st,
        &intent(
            1,
            Op::Give {
                key: key("log"),
                count: 70,
            },
        ),
    )
    .unwrap();
    run(
        &mut st,
        &intent(
            1,
            Op::Give {
                key: key("pick"),
                count: 1,
            },
        ),
    )
    .unwrap();
    run(&mut st, &intent(1, inv(InvKind::Select, 2, 0, 0))).unwrap();
    run(&mut st, &intent(1, Op::WearHeld { amount: 2 })).unwrap();
    run(&mut st, &intent(1, inv(InvKind::Click, 0, 0, 1))).unwrap();
    run(
        &mut st,
        &intent(
            1,
            Op::BindRespawn {
                pos: [1.0, 2.0, 3.0],
                bed: None,
            },
        ),
    )
    .unwrap();
    run(&mut st, &intent(2, Op::SwitchMode(Mode::Creative))).unwrap();
    let core = st.remove(2).unwrap();
    let mut core = core;
    core.inv.inv.set(3, Some::<ItemStack>(tagged));
    st.insert(2, core, 5);
    st
}

#[test]
fn state_codec_roundtrips_and_rejects_damage() {
    let st = busy_state();
    let sys = PlayerSystem::with_state(st.clone());
    assert_eq!(sys.version(), 2);
    let bytes = sys.save();
    let back = sys.restore(2, &bytes).unwrap();
    assert_eq!(back.save(), bytes);
    assert_eq!(back.state().core(1), st.core(1));
    assert_eq!(back.state().core(2), st.core(2));
    assert_eq!(
        (back.state().rev(1), back.state().updated_ms(2)),
        (st.rev(1), Some(5))
    );
    assert!(sys.restore(3, &bytes).is_err());
    assert!(sys.restore(2, &bytes[..bytes.len() - 1]).is_err());
    let mut extra = bytes.clone();
    extra.push(0);
    assert!(sys.restore(2, &extra).is_err());
}

#[test]
fn stage_codec_roundtrips_and_applies_identically() {
    let mut st = state_with(&[1]);
    let stage = {
        let view: &dyn PlayerRead = &st;
        let mut stage = PlayerStage::default();
        for op in [
            Op::Give {
                key: key("log"),
                count: 5,
            },
            inv(InvKind::Click, 0, 0, 0),
            inv(InvKind::Lock, 11, 0, 0),
            inv(InvKind::Lock, 4, 0, 0),
            Op::SwitchMode(Mode::Creative),
            Op::BindRespawn {
                pos: [0.0; 3],
                bed: Some([1, 2, 3]),
            },
        ] {
            let c = PlayerDomain::check(view, &intent(1, op)).unwrap();
            PlayerDomain::apply(view, &mut stage, &c.plan).unwrap();
        }
        stage
    };
    let bytes = stage.encode();
    let decoded = PlayerStage::decode(&bytes).unwrap();
    assert_eq!(decoded, stage);
    assert_eq!(decoded.encode(), bytes);
    assert!(PlayerStage::decode(&bytes[..bytes.len() - 2]).is_err());
    commit(&mut st, decoded, 7);
    assert_eq!(
        st.core(1).unwrap().inv.locked,
        vec![4, 11],
        "锁定格表随差量写入并升序"
    );
    // 同一暂存里后一个 apply 看得到前一个的结果：点选拿起了刚放入的 5 件原木。
    assert_eq!(st.core(1).unwrap().inv.cursor.0.map(|s| s.count), Some(5));
    assert_eq!(st.core(1).unwrap().mode, Mode::Creative);
    assert!(PlayerStage::default().is_empty());
}

#[test]
fn commit_is_deterministic_and_empty_stage_keeps_revision() {
    let (a, b) = (busy_state(), busy_state());
    assert_eq!(
        PlayerSystem::with_state(a.clone()).save(),
        PlayerSystem::with_state(b).save()
    );
    let mut a = a;
    let rev = a.rev(1);
    commit(&mut a, PlayerStage::default(), 99);
    assert_eq!(a.rev(1), rev);
    let ghost = PlayerStage::decode(&PlayerStage::default().encode()).unwrap();
    commit(&mut a, ghost, 99);
    assert_eq!(a.updated_ms(1), Some(1_000));
}

#[test]
fn module_registers_and_commits_through_world() {
    let mut set = ModuleSet::new();
    set.add(PlayerModule::new(reg()));
    let mut w = set
        .build(WorldConfig {
            seed: 1,
            tick_ms: 50,
            threads: 1,
        })
        .unwrap();
    assert_eq!(
        w.snapshot_of::<PlayersSnapshot>(PLAYER_ID).unwrap().1.revs,
        vec![]
    );
    let cmd = |op, payload| RawCmd {
        target: PLAYER_ID.into(),
        player: 1,
        op,
        expected_revision: 0,
        payload,
    };
    let mut ghost = PlayerStage::default();
    {
        let st = state_with(&[3]);
        let view: &dyn PlayerRead = &st;
        let c = PlayerDomain::check(view, &intent(3, Op::SwitchMode(Mode::Creative))).unwrap();
        PlayerDomain::apply(view, &mut ghost, &c.plan).unwrap();
    }
    assert!(w.submit(cmd(1, ghost.encode())).is_err());
    assert!(w.submit(cmd(2, b"junk".to_vec())).is_err());
    assert!(w.submit(cmd(3, PlayerStage::default().encode())).is_ok());
    assert_eq!(MANIFEST.domains, &[PLAYER_ID]);
}

#[test]
fn progress_ops_stage_roundtrip_and_state_codec_tail() {
    let mut st = state_with(&[1, 2]);
    // 默认进度不写入额外尾段，往返后仍全零。
    let base_bytes = PlayerSystem::with_state(st.clone()).save();
    run(&mut st, &intent(1, Op::AwardXp { amount: 60 })).unwrap();
    run(&mut st, &intent(1, Op::SpendXp { amount: 25 })).unwrap();
    assert!(run(&mut st, &intent(1, Op::SpendXp { amount: 100 })).is_err());
    run(&mut st, &intent(1, Op::BumpEnchNonce)).unwrap();

    let stage = {
        let view: &dyn PlayerRead = &st;
        let mut s = PlayerStage::default();
        for op in [Op::AwardXp { amount: 10 }, Op::BumpEnchNonce] {
            let c = PlayerDomain::check(view, &intent(1, op)).unwrap();
            PlayerDomain::apply(view, &mut s, &c.plan).unwrap();
        }
        s
    };
    let decoded_stage = PlayerStage::decode(&stage.encode()).unwrap();
    assert_eq!(decoded_stage, stage);
    commit(&mut st, decoded_stage, 10);
    let p = st.core(1).unwrap().progress;
    assert_eq!((p.xp, p.total_xp_earned, p.ench_nonce), (45, 70, 2));

    let sys = PlayerSystem::with_state(st.clone());
    let with_tail = sys.save();
    assert!(with_tail.len() > base_bytes.len());
    let back = sys.restore(2, &with_tail).unwrap();
    assert_eq!(back.state().core(1).unwrap().progress, p);
    assert_eq!(
        back.state().core(2).unwrap().progress,
        mw_items::PlayerProgress::default()
    );
    // 旧档（无 MWPG 尾段）读取为全零。
    let legacy = sys.restore(2, &base_bytes).unwrap();
    assert_eq!(
        legacy.state().core(1).unwrap().progress,
        mw_items::PlayerProgress::default()
    );
}

#[test]
fn legacy_v1_dual_bag_restore_keeps_survival_authoritative() {
    use mw_runtime::{Reader, Writer};
    let st = state_with(&[1]);
    let sys = PlayerSystem::with_state(st.clone());
    // 构造 v1 格式单玩家：survival 第 0 格放 stone×5（选中格 3），creative 第 0 格放 log×10（选中格 7）。
    let mut survival = mw_items::PlayerInv::new();
    survival.inv.set(0, Some(stack(st.registry(), "stone", 5)));
    survival.select(3);
    let mut creative = mw_items::PlayerInv::new();
    creative.inv.set(0, Some(stack(st.registry(), "log", 10)));
    creative.select(7);
    let write_legacy_inv = |w: &mut Writer, p: &mw_items::PlayerInv| {
        w.u32(p.selected as u32).u32(0).u8(0); // selected, locked=0, cursor=None
        for inv in [
            &p.inv,
            &p.upgrades,
            &p.back,
            &p.pack,
            &p.off,
            &p.trinkets,
            &p.armor,
        ] {
            w.u32(inv.len() as u32);
            for s in inv.slots() {
                match s {
                    None => {
                        w.u8(0);
                    }
                    Some(st) => {
                        w.u8(1).str(&reg().get(st.item).key).u32(st.count).u32(0);
                    }
                }
            }
        }
    };
    let mut w = Writer::new();
    w.u32(1).u64(1).u64(1).u64(0).u8(Mode::Creative.code());
    for v in [0.0f64; 3] {
        w.u64(v.to_bits());
    }
    w.u32(0).u32(0).u8(0);
    write_legacy_inv(&mut w, &survival);
    write_legacy_inv(&mut w, &creative);
    let raw = w.finish();
    assert!(Reader::new(&raw).u32().is_ok());
    let migrated = sys.restore(1, &raw).unwrap();
    let c = migrated.state().core(1).unwrap();
    assert_eq!(c.mode, Mode::Creative);
    assert_eq!(c.inv.selected, 3, "选中格以生存为准");
    assert_eq!(c.inv.inv.get(0).map(|s| s.count), Some(5));
    assert_eq!(total(migrated.state(), 1, "log"), 10);
}
