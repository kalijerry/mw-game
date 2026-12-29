//! 跨维掉落物传送守恒测试：目标维写入失败时保留源维掉落并作废日志，成功时携带 `DEFAULT_FRAME` 并授票。

use super::dims::cinder_rift_id;
use super::portal_drops::step_portal_drops;
use crate::authority::handoff::HandoffLog;
use crate::authority::load_tickets::portal::PORTAL_TICKET_OWNER;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::TERRAIN_ID;
use crate::authority::TerrainModule;
use mw_journal::Kind;
use mw_mainline::BLOCK_CINDER_PORTAL;
use mw_mod_drops::{DropsModule, DropsSnapshot, DEFAULT_FRAME, DROPS_ID};
use mw_runtime::{
    BuildError, Builder, Context, Module, ModuleSet, RawCmd, System, Wake, WorldConfig,
};
use mw_world::{BlockPos, Chunk, ChunkPos, LocalPos, NameTable};
use mw_worldgen::mainline::CINDER_RIFT_SPAWN;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

struct FailingDropsModule;

struct FailingDropsSystem;

impl System for FailingDropsSystem {
    type Snapshot = DropsSnapshot;
    fn name(&self) -> &'static str {
        DROPS_ID
    }
    fn tick(&mut self, _ctx: &mut Context<'_>) -> Wake {
        Wake::Idle
    }
    fn command(&mut self, _now_ms: u64, _payload: &[u8]) -> Result<Vec<u8>, String> {
        Err("forced target drop failure".into())
    }
    fn snapshot(&self) -> Self::Snapshot {
        DropsSnapshot::default()
    }
    fn save(&self) -> Vec<u8> {
        Vec::new()
    }
    fn restore(&self, _version: u32, _bytes: &[u8]) -> Result<Self, String> {
        Ok(Self)
    }
}

impl Module for FailingDropsModule {
    fn id(&self) -> &'static str {
        DROPS_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(FailingDropsSystem)
    }
}

fn setup_overworld(fail_target: bool) -> (AuthorityState, mw_worldgen::dimension::DimensionId) {
    let blocks = Arc::new(NameTable::from_names(vec![
        "base:air".into(),
        "base:stone".into(),
        BLOCK_CINDER_PORTAL.into(),
    ]));
    let items = Arc::new(NameTable::from_names(vec!["stone".into()]));
    let mut main_mods = ModuleSet::new();
    main_mods.add(TerrainModule::new((*blocks).clone(), Default::default()));
    main_mods.add(DropsModule);
    let main_world = main_mods.build(WorldConfig::default()).unwrap();

    let mut st = AuthorityState::for_test(
        main_world,
        blocks.clone(),
        items,
        Default::default(),
        Default::default(),
    );
    let mut c = Chunk::default();
    c.set(LocalPos::new(2, 1, 2), mw_world::BlockId(2));
    st.install_with_limit(ChunkPos::new(0, 0, 0), c, 16, &[ChunkPos::new(0, 0, 0)])
        .unwrap();

    let rev = st.world.revision(DROPS_ID).unwrap();
    st.world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op: rev + 1,
            expected_revision: rev,
            payload: b"spawn 2500 1500 2500 0 0 0 0 7 0".to_vec(),
        })
        .unwrap();
    st.world.advance(50).unwrap();

    let target = cinder_rift_id().unwrap();
    let mut dst_mods = ModuleSet::new();
    dst_mods.add(TerrainModule::new((*blocks).clone(), Default::default()));
    if fail_target {
        dst_mods.add(FailingDropsModule);
    } else {
        dst_mods.add(DropsModule);
    }
    let dst_world = dst_mods.build(WorldConfig::default()).unwrap();
    st.route.dims.mount(target.clone());
    st.add_extra_dim_for_test(target.clone(), dst_world, Default::default());
    (st, target)
}

#[test]
fn portal_drops_keeps_source_and_voids_journal_when_target_spawn_fails() {
    let (mut st, target) = setup_overworld(true);
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("mw_portal_drop_fail_{stamp}"));
    let _ = std::fs::create_dir_all(&dir);
    st.storage.handoff = Some(HandoffLog::open(&dir).unwrap());

    step_portal_drops(&mut st, 100).unwrap();

    let src = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
    let src_total: u32 = src.drops.iter().map(|d| d.count).sum();
    assert_eq!(src_total, 7, "目标维写入失败时源维掉落物绝不能被吞没");

    let tickets = st.in_dim(&target, |s| s.load_tickets.list().len()).unwrap();
    assert_eq!(tickets, 0, "失败时不应授予目标加载票");

    let records: Vec<_> = st
        .storage
        .handoff
        .as_ref()
        .unwrap()
        .journal()
        .scan(0)
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert!(
        records.iter().any(|r| r.kind == Kind::Applied)
            && records.iter().any(|r| r.kind == Kind::Fault),
        "失败后日志须写入作废标记，实际记录={records:?}"
    );
    drop(st);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn portal_drops_transfers_with_default_frame_and_grants_arrival_ticket() {
    let (mut st, target) = setup_overworld(false);
    step_portal_drops(&mut st, 200).unwrap();

    let src = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
    assert!(src.drops.is_empty(), "成功传送后源维应已移除");

    let (dst_total, frame_ok, ticket_ok) = st
        .in_dim(&target, |s| {
            let dst = s.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
            let total: u32 = dst.drops.iter().map(|d| d.count).sum();
            let frame_ok = dst
                .drops
                .first()
                .is_some_and(|d| dst.location_of(d.id).frame == DEFAULT_FRAME);
            let want_chunk = BlockPos::new(
                CINDER_RIFT_SPAWN[0],
                CINDER_RIFT_SPAWN[1] + 1,
                CINDER_RIFT_SPAWN[2],
            )
            .chunk();
            let ticket_ok = s
                .load_tickets
                .list()
                .iter()
                .any(|t| t.owner == PORTAL_TICKET_OWNER && t.center == want_chunk);
            (total, frame_ok, ticket_ok)
        })
        .unwrap();
    assert_eq!(dst_total, 7, "目标维须完整收到 7 件掉落物");
    assert!(frame_ok, "参考系须为 DEFAULT_FRAME ({DEFAULT_FRAME})");
    assert!(ticket_ok, "目标维抵达落点区块须收到限时加载票");
    let _ = TERRAIN_ID;
}
