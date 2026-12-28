//! 农区设备出货盘取出入包：满包保护（失败不吞物）与双人争抢（先到者得、不重复发放）。

use super::super::domain_tests::{registry, POS};
use super::super::*;
use super::TERMINAL;
use crate::authority::command::AuthorityCommand;
use crate::authority::exec_factory::run_factory_cmd;
use crate::authority::pack_wire;
use crate::authority::players::Players;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::TerrainModule;
use mw_items::ItemStack;
use mw_mod_factory::Kind;
use mw_mod_player::{PlayerCore, Pose};
use mw_runtime::{ModuleSet, PackPlan, WorldConfig};
use mw_session::{Digest, OpId, Phase, PlayerId};
use mw_world::{BlockDef, BlockRegistry, Chunk, NameTable, AIR};
use std::collections::BTreeMap;
use std::sync::Arc;

pub(super) fn all_plan() -> PackPlan {
    PackPlan {
        ordered: mw_packs::builtin().manifests(),
    }
}

fn state_with_blocks(
    blocks: &[(BlockPos, &'static str)],
) -> (tempfile::TempDir, AuthorityState, TerrainSnapshot) {
    let dir = tempfile::tempdir().unwrap();
    let mut reg = registry();
    let mut chunk = Chunk::filled(AIR);
    chunk.set(POS.local(), reg.lookup("base:crusher").unwrap());
    for &(pos, name) in blocks {
        let id = reg
            .lookup(name)
            .unwrap_or_else(|| reg.register(BlockDef::solid(name, 0)).unwrap());
        chunk.set(pos.local(), id);
    }
    let (items, recipes) = pack_wire::build(&all_plan()).unwrap();
    let mut host = FactoryHost::open(&reg, items, &recipes, 1, None, 0).expect("factory");
    host.set_plan(all_plan());
    let snap = TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk.clone())]),
    };
    let revs = BTreeMap::from([([0, 0, 0], 1)]);
    host.step(&snap, &revs, 0).unwrap();

    let names = Arc::new(NameTable::from_registry(&reg));
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(
        (*names).clone(),
        [(ChunkPos::new(0, 0, 0), chunk)].into(),
    ));
    let world = set.build(WorldConfig::default()).unwrap();
    let (p_items, p_recipes) = pack_wire::build(&all_plan()).unwrap();
    let item_names = Arc::new(NameTable::from_names(
        p_items
            .ids()
            .map(|id| format!("base:{}", p_items.get(id).key))
            .collect(),
    ));
    let mut st = AuthorityState::for_test(
        world,
        names,
        item_names,
        Default::default(),
        Default::default(),
    );
    st.storage.save_dir = dir.path().to_path_buf();
    st.players = Players::new(Arc::new(p_items), Arc::new(p_recipes));
    st.chunk_revs = revs;
    st.factory = Some(host);
    (dir, st, snap)
}

fn admit_near(st: &mut AuthorityState, player: PlayerId, pos: BlockPos) {
    let pose = Pose {
        pos: [pos.x as f64 + 0.5, pos.y as f64 - 1.0, pos.z as f64 + 2.5],
        yaw: 0.0,
        pitch: 0.0,
    };
    let mut core = PlayerCore::new(pose);
    for s in 0..core.active().inv.len() {
        core.active_mut().inv.set(s, None);
    }
    st.players.admit(player, None, pose.pos, 0);
    st.players.state.insert(player.0, core, 0);
}

fn take_cmd(pos: BlockPos, item: &str, n: u32, expect_rev: u64) -> AuthorityCommand {
    AuthorityCommand::Factory {
        pos: [pos.x, pos.y, pos.z],
        kind: Kind::Take.code(),
        item: item.into(),
        count: n,
        expect_rev,
    }
}

fn prep_op(st: &mut AuthorityState, p: PlayerId, tok: u64, op: OpId, d: Digest) {
    match st.online.sessions.phase(p) {
        Phase::Connecting => {
            st.online.sessions.secure_verified(p);
            st.online.sessions.authenticated(p, tok).unwrap();
        }
        Phase::Suspended { since_ms } => {
            st.online.sessions.resume(p, tok, 0, since_ms, 0).unwrap();
        }
        _ => {}
    }
    st.online.sessions.submit(p, op, d).unwrap();
}

#[test]
fn farm_device_tray_protects_full_bag_and_serializes_concurrent_takes() {
    let (_dir, mut st, snap) = state_with_blocks(&[
        (TERMINAL, "base:sap_tap"),
        (TERMINAL.offset([1, 0, 0]), "base:log_maple"),
    ]);
    let revs = BTreeMap::from([([0, 0, 0], 1)]);
    let host = st.factory.as_mut().unwrap();
    // 汁嘴每 10 分钟出 1/4 份树液，40 分钟凑满 1 件枫糖浆。
    host.step(&snap, &revs, 2_400_000).unwrap();
    let at = [TERMINAL.x, TERMINAL.y, TERMINAL.z];
    let page = mw_packs::SitePage::decode(&host.window_data(at).unwrap()).unwrap();
    assert!(page.actions.iter().any(|a| a.key == "take:syrup_maple:1"));
    assert_eq!(
        host.state_mut().site_tray(TERMINAL),
        vec![("syrup_maple".into(), 1)]
    );

    let p1 = PlayerId(11);
    let p2 = PlayerId(12);
    let (t1, t2) = ([1u8; 32], [2u8; 32]);
    admit_near(&mut st, p1, TERMINAL);
    admit_near(&mut st, p2, TERMINAL);

    // 玩家 1 背包塞满石头：取出被拒，出货盘数量保持不变。
    let stone = st.players.registry().id("stone").unwrap();
    let max_stone = st.players.registry().max_stack(stone);
    let mut full_core = st.players.core(p1).unwrap().clone();
    let slots = full_core.active().inv.len();
    for s in 0..slots {
        full_core
            .active_mut()
            .inv
            .set(s, Some(ItemStack::new(stone, max_stone)));
    }
    st.players.state.insert(p1.0, full_core, 1);
    prep_op(&mut st, p1, 101, OpId(1), Digest(1));
    let denied = run_factory_cmd(
        &mut st,
        &t1,
        (p1, OpId(1), Digest(1)),
        &take_cmd(TERMINAL, "syrup_maple", 1, 0),
        10,
    );
    assert!(denied.is_err(), "满包必须拒绝取出");
    assert_eq!(
        st.factory.as_mut().unwrap().state_mut().site_tray(TERMINAL),
        vec![("syrup_maple".into(), 1)],
        "满包失败不能吞物"
    );

    // 清空玩家 1 背包后双人争抢：先到者得，后到者被拒且不重复发放。
    let mut empty_core = st.players.core(p1).unwrap().clone();
    for s in 0..empty_core.active().inv.len() {
        empty_core.active_mut().inv.set(s, None);
    }
    st.players.state.insert(p1.0, empty_core, 2);
    prep_op(&mut st, p1, 101, OpId(2), Digest(2));
    let first = run_factory_cmd(
        &mut st,
        &t1,
        (p1, OpId(2), Digest(2)),
        &take_cmd(TERMINAL, "syrup_maple", 1, 0),
        20,
    );
    assert!(first.is_ok(), "玩家 1 应成功取走: {first:?}");
    prep_op(&mut st, p2, 201, OpId(1), Digest(3));
    let second = run_factory_cmd(
        &mut st,
        &t2,
        (p2, OpId(1), Digest(3)),
        &take_cmd(TERMINAL, "syrup_maple", 1, 0),
        21,
    );
    assert!(second.is_err(), "玩家 2 争抢已空出货盘必须被拒");
    let syrup = st.players.registry().id("syrup_maple").unwrap();
    let c1 = st.players.core(p1).unwrap().active().inv.count(syrup);
    let c2 = st.players.core(p2).unwrap().active().inv.count(syrup);
    assert_eq!((c1, c2), (1, 0));
}

mod hopper;
