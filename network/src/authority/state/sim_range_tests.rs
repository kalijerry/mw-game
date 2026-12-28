//! 权威服掉落物模拟距离范围集成测试：验证大环、载具、乘员与强制加载区块的门控联动。

use super::super::{drop_space::ServerSpaceDrops, pack_wire, terrain::TerrainModule};
use super::AuthorityState;
use crate::authority::{hash_ticket, Aboard};
use mw_mod_drops::{DropLocation, DropsSnapshot, DROPS_ID};
use mw_motion::{Drive, Quat, Seat};
use mw_ring::RingShape;
use mw_runtime::{ModuleSet, RawCmd, WorldConfig};
use mw_session::PlayerId;
use mw_space_walk::Ring;
use mw_world::{BlockDef, BlockId, BlockPos, ChunkPos, Coord, NameTable, Registry};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

fn build_state() -> AuthorityState {
    let mut reg = Registry::new();
    for name in [
        "base:stone",
        "base:planks",
        "base:vehicle_wheel",
        "base:vehicle_engine",
        "base:vehicle_core",
    ] {
        reg.register(BlockDef::solid(name, 1)).unwrap();
    }
    let blocks = Arc::new(NameTable::from_registry(&reg));
    let items = Arc::new(NameTable::from_names(vec!["base:stone".into()]));
    let sim_gate = mw_mod_drops::SimGate::new();
    let space_drops = ServerSpaceDrops::default();
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new((*blocks).clone(), BTreeMap::new()));
    pack_wire::add_drops_with_field(
        &mut set,
        None,
        &blocks,
        None,
        Arc::new(crate::authority::drop_field::ServerDropField::default()),
        Arc::new(space_drops.clone()),
        sim_gate.clone(),
    );
    let world = set
        .build(WorldConfig {
            tick_ms: 50,
            threads: 1,
            ..Default::default()
        })
        .unwrap();
    let mut st = AuthorityState::for_test(
        world,
        blocks,
        items,
        Arc::new(std::sync::RwLock::new(BTreeMap::new())),
        BTreeMap::new(),
    );
    st.space_drops = space_drops;
    st.drop_sim_gate = sim_gate;
    st
}

fn spawn_space_drop(st: &mut AuthorityState, op: u64, space: u32, x_mm: i32, y_mm: i32) {
    let rev = st.world.revision(DROPS_ID).unwrap();
    let payload =
        format!("spawn_in {x_mm} {y_mm} 500 0 0 0 0 1 1000 base:overworld 1 {space} space:{space}");
    st.world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op,
            expected_revision: rev,
            payload: payload.into_bytes(),
        })
        .unwrap();
}

fn drop_of(st: &AuthorityState, id: u64) -> mw_mod_drops::DropView {
    let snap = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
    *snap.drops.iter().find(|d| d.id == id).unwrap()
}

fn grant_player(st: &mut AuthorityState, id: PlayerId, feet: [f32; 3]) {
    let digest = hash_ticket(&[id.0 as u8; 32]);
    let pos = BlockPos::new(
        feet[0].floor() as Coord,
        feet[1].floor() as Coord,
        feet[2].floor() as Coord,
    );
    st.grants.grant(digest, id, 1, pos.chunk()).unwrap();
    st.stand_for_test(id, feet);
}

#[test]
fn far_unoccupied_ring_and_vehicle_freeze_while_occupied_and_forced_stay_active() {
    let mut st = build_state();
    // 1. 启动一辆位于原点附近的真实载具（空间编号从 1 开始）。
    let names = st.catalog.block_names.clone();
    let (craft_id, world) = st
        .decks
        .launch_car_for_test(&names, mw_fleet::UniformGravity::overworld());
    st.decks.step_yard_for_test(&world, 50);

    // 2. 放置两座远离原点的熔星炉小环。
    let shape = RingShape::for_dimensions(480, 80).unwrap();
    let wrap = mw_space_store::Wrap::new(shape.along(), shape.around());
    let mk_ring = |at: [f64; 3]| Ring {
        seat: Seat {
            at,
            turn: Quat::IDENTITY,
        },
        drive: Drive::steady(0, 0.0, 0.0),
    };
    let far_ring_a = st
        .decks
        .ring_space_for_test(
            wrap,
            mk_ring([10_000.0, 0.0, 0.0]),
            &[(BlockPos::new(0, 0, 0), BlockId(1))],
        )
        .0;
    let far_ring_b = st
        .decks
        .ring_space_for_test(
            wrap,
            mk_ring([20_000.0, 0.0, 0.0]),
            &[(BlockPos::new(0, 0, 0), BlockId(1))],
        )
        .0;

    spawn_space_drop(&mut st, 1, craft_id, 500, 1500);
    spawn_space_drop(&mut st, 2, far_ring_a, 500, 5000);
    spawn_space_drop(&mut st, 3, far_ring_b, 500, 5000);

    // 玩家站在 far_ring_a 上：far_ring_a（有人）活跃；原点载具与 far_ring_b（无人且远）冻结。
    grant_player(&mut st, PlayerId(7), [10_000.5, -70.0, 0.5]);
    st.board_for_test(
        PlayerId(7),
        Aboard {
            space: far_ring_a,
            feet: [0.5, 0.0, 0.5],
            yaw: 0.0,
            pitch: 0.0,
        },
    );
    // 同步一次让 pose_now 的外层区块也在授权范围内。
    let aboard_feet = st
        .decks
        .at(far_ring_a, st.world.now_ms())
        .unwrap()
        .placed
        .point_out([0.5, 0.0, 0.5]);
    let aboard_chunk = BlockPos::new(
        aboard_feet[0].floor() as Coord,
        aboard_feet[1].floor() as Coord,
        aboard_feet[2].floor() as Coord,
    )
    .chunk();
    st.grants
        .grant(hash_ticket(&[7; 32]), PlayerId(7), 1, aboard_chunk)
        .unwrap();

    for _ in 0..25 {
        st.step_world().unwrap();
    }
    let snap = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
    assert_eq!(
        snap.location_of(0),
        DropLocation::in_space("base:overworld", craft_id),
        "vehicle drop must stay inside the vehicle"
    );
    let craft_d = drop_of(&st, 0);
    let ring_a_d = drop_of(&st, 1);
    let ring_b_d = drop_of(&st, 2);
    assert_eq!(craft_d.delay, 1.0, "far unoccupied vehicle must freeze");
    assert_eq!(craft_d.age, 0.0);
    assert_eq!(craft_d.pos, [0.5, 1.5, 0.5]);
    assert_eq!(ring_a_d.delay, 0.0, "occupied ring must keep advancing");
    assert!(ring_a_d.age > 0.0);
    assert_eq!(ring_b_d.delay, 1.0, "far unoccupied ring must freeze");
    assert_eq!(ring_b_d.age, 0.0);
    assert_eq!(ring_b_d.pos, [0.5, 5.0, 0.5]);

    // 强制加载原点载具所在区块后，远处的无人载具也必须恢复推进。
    st.set_forced_sim_chunks(BTreeSet::from([ChunkPos::new(0, 0, 0)]));
    for _ in 0..25 {
        st.step_world().unwrap();
    }
    let craft_resumed = drop_of(&st, 0);
    let ring_b_still_frozen = drop_of(&st, 2);
    assert_eq!(
        craft_resumed.delay, 0.0,
        "forced chunk must keep far vehicle active"
    );
    assert!(craft_resumed.age > 0.0);
    assert_eq!(ring_b_still_frozen.delay, 1.0);
    assert_eq!(ring_b_still_frozen.age, 0.0);

    // 强制加载 far_ring_b 甲板区块后，far_ring_b 恢复推进（但环心空洞不算）。
    let deck_y = (-(shape.radius() - shape.rim()) / 16.0).floor() as Coord;
    let ring_b_cx: Coord = 20_000 / 16;
    st.set_forced_sim_chunks(BTreeSet::from([ChunkPos::new(ring_b_cx, 0, 0)]));
    for _ in 0..25 {
        st.step_world().unwrap();
    }
    assert_eq!(
        drop_of(&st, 2).delay,
        1.0,
        "hollow center must not activate ring"
    );
    st.set_forced_sim_chunks(BTreeSet::from([ChunkPos::new(ring_b_cx, deck_y, 0)]));
    for _ in 0..25 {
        st.step_world().unwrap();
    }
    let ring_b_resumed = drop_of(&st, 2);
    assert_eq!(
        ring_b_resumed.delay, 0.0,
        "forced deck chunk must activate ring"
    );
    assert!(ring_b_resumed.age > 0.0);
}

#[test]
fn sim_cache_tracks_mounts_drops_and_call_order_with_drop_gate() {
    use crate::authority::terrain::TERRAIN_ID;
    use mw_world::Chunk;

    let mut st = build_state();
    grant_player(&mut st, PlayerId(1), [0.5, 1.0, 0.5]);
    st.grants.set_sim_distance(1);

    let near = ChunkPos::new(0, 0, 0);
    let far = ChunkPos::new(8, 0, 0);
    // 挂载 near，先跑物理更新缓存，再跑 sync_drop_sim_gate 仍须同步至门控。
    let mount_near = crate::authority::terrain::mount::encode(near, Some(&Chunk::default()));
    st.world
        .install_host_result(TERRAIN_ID, mount_near)
        .unwrap();
    let sim = st.sim_range();
    let (_, terrain) = st
        .dim
        .world
        .snapshot_of::<crate::authority::terrain::TerrainSnapshot>(TERRAIN_ID)
        .unwrap();
    st.dim.sim_cache.refresh_terrain(sim.as_ref(), terrain);
    assert_eq!(st.sim_cache.terrain_picked(), &[near]);
    st.sync_drop_sim_gate();
    let snap = st.drop_sim_gate.snapshot().unwrap();
    assert!(snap.contains(&[near.x, near.y, near.z]));
    assert!(!snap.contains(&[far.x, far.y, far.z]));

    // 仅编辑方块不应触发驻留变更，缓存结果保持一致。
    let rev = st.world.revision(TERRAIN_ID).unwrap();
    st.world
        .submit(RawCmd {
            target: TERRAIN_ID.into(),
            player: 1,
            op: 1,
            expected_revision: rev,
            payload: b"place 1 1 1 base:stone".to_vec(),
        })
        .unwrap();
    let (_, terrain) = st
        .dim
        .world
        .snapshot_of::<crate::authority::terrain::TerrainSnapshot>(TERRAIN_ID)
        .unwrap();
    st.dim.sim_cache.refresh_terrain(sim.as_ref(), terrain);
    assert_eq!(st.sim_cache.terrain_picked(), &[near]);

    // 挂载远端区块并加入强制模拟集合，随后卸下，缓存与门控均须立即同步。
    let mount_far = crate::authority::terrain::mount::encode(far, Some(&Chunk::default()));
    st.world.install_host_result(TERRAIN_ID, mount_far).unwrap();
    st.set_forced_sim_chunks(BTreeSet::from([far]));
    st.sync_drop_sim_gate();
    let snap = st.drop_sim_gate.snapshot().unwrap();
    assert!(snap.contains(&[far.x, far.y, far.z]));

    let drop_far = crate::authority::terrain::mount::encode(far, None);
    st.world.install_host_result(TERRAIN_ID, drop_far).unwrap();
    st.set_forced_sim_chunks(BTreeSet::new());
    st.sync_drop_sim_gate();
    let snap = st.drop_sim_gate.snapshot().unwrap();
    assert!(!snap.contains(&[far.x, far.y, far.z]));
}
