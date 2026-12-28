//! 权威服务端统一维度重力表（`mw_physics::GravityTable`）与大环内甲板接线测试。
use super::AuthorityState;
use crate::authority::pack_wire;
use crate::authority::presence;
use crate::authority::terrain::{TerrainModule, TerrainSnapshot, TERRAIN_ID};
use mw_mod_drops::{DropsSnapshot, SpaceResolver, DROPS_ID};
use mw_motion::{Drive, Quat, Seat};
use mw_physics::{GravityField, UniformGravity};
use mw_ring::RingShape;
use mw_runtime::{ModuleSet, RawCmd, WorldConfig};
use mw_space_walk::Ring;
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos, LocalPos, NameTable, AIR};
use mw_worldgen::dimension::DimensionId;
use std::collections::BTreeMap;
use std::sync::Arc;

const STONE: BlockId = BlockId(1);
const SAND: BlockId = BlockId(2);
const P0: ChunkPos = ChunkPos::new(0, 0, 0);

fn base_names() -> Arc<NameTable> {
    Arc::new(NameTable::from_names(vec![
        "base:air".to_owned(),
        "base:stone".to_owned(),
        "base:sand".to_owned(),
        "base:torch_floor".to_owned(),
    ]))
}

fn flat_host(put: &[(BlockPos, BlockId)], with_drops: bool) -> AuthorityState {
    let mut chunks = BTreeMap::new();
    for cx in -1..=1 {
        for cy in -1..=1 {
            for cz in -1..=1 {
                let mut chunk = Chunk::filled(AIR);
                if cy == 0 {
                    for x in 0..16u8 {
                        for z in 0..16u8 {
                            chunk.set(LocalPos::new(x, 0, z), STONE);
                        }
                    }
                }
                chunks.insert(ChunkPos::new(cx, cy, cz), chunk);
            }
        }
    }
    for &(p, b) in put {
        if let Some(c) = chunks.get_mut(&p.chunk()) {
            c.set(p.local(), b);
        }
    }
    let names = base_names();
    let drop_field = crate::authority::drop_field::ServerDropField::default();
    let space_drops = crate::authority::drop_space::ServerSpaceDrops::default();
    let drop_sim_gate = mw_mod_drops::SimGate::new();
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new((*names).clone(), chunks));
    if with_drops {
        pack_wire::add_drops_with_field(
            &mut set,
            None,
            &names,
            None,
            Arc::new(drop_field.clone()),
            Arc::new(space_drops.clone()),
            drop_sim_gate.clone(),
        );
    }
    let world = set
        .build(WorldConfig {
            tick_ms: 50,
            ..Default::default()
        })
        .unwrap();
    let mut st = AuthorityState::for_test(
        world,
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    );
    st.drop_field = drop_field;
    st.space_drops = space_drops;
    st.drop_sim_gate = drop_sim_gate;
    st
}

fn block_at(st: &AuthorityState, p: BlockPos) -> BlockId {
    let (_, terrain) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID).unwrap();
    terrain.chunks[&p.chunk()].get(p.local())
}

#[test]
fn zero_gravity_dimension_does_not_drop_floating_sand() {
    let start = BlockPos::new(3, 6, 3);
    let rest = BlockPos::new(3, 1, 3);
    let mut st = flat_host(&[(start, SAND)], false);
    st.set_dimension_gravity(DimensionId::main().as_str(), UniformGravity::zero());
    assert_eq!(st.cur_dim_gravity(), UniformGravity::zero());
    assert_eq!(st.wildlife.gravity(), [0.0, 0.0, 0.0]);
    assert_eq!(st.decks.dim_gravity_accel(), [0.0, 0.0, 0.0]);

    for _ in 0..20 {
        st.world.advance(60).unwrap();
        st.step_physics().unwrap();
    }
    assert_eq!(
        block_at(&st, start),
        SAND,
        "零重力维度下服务端悬空沙块不得沿 -Y 下落"
    );
    assert!(st.dirty_chunks.is_empty(), "零重力下不应产生地形写入");

    st.set_dimension_gravity(DimensionId::main().as_str(), UniformGravity::overworld());
    for _ in 0..20 {
        st.world.advance(60).unwrap();
        st.step_physics().unwrap();
    }
    assert_eq!(block_at(&st, start), AIR, "恢复重力后原格应腾空");
    assert_eq!(block_at(&st, rest), SAND, "恢复重力后沙块应落回地面");
}

#[test]
fn low_gravity_dimension_unifies_voxel_fleet_presence_and_drops() {
    let mut st = flat_host(&[], true);
    let low = UniformGravity::new(20.0, 0.25, [0.0, -1.0, 0.0]).unwrap();
    let expected = low.sample(DimensionId::main().as_str(), [0.0; 3], 0).accel;
    assert_eq!(expected, [0.0, -5.0, 0.0]);

    st.set_dimension_gravity(DimensionId::main().as_str(), low);
    assert_eq!(
        *st.gravity_table()
            .get_dimension(DimensionId::main().as_str()),
        low
    );
    assert_eq!(st.wildlife.gravity(), expected);
    assert_eq!(st.decks.dim_gravity_accel(), expected);
    assert_eq!(st.space_drops.world_gravity(), Some(expected));
    assert_eq!(presence::sample_frame(&st, None, 0).gravity_local, expected);
    {
        let yard = st.dim.decks.ready(&st.catalog.block_names).unwrap();
        assert_eq!(yard.fleet.gravity_sample([0.0; 3], 0).accel, expected);
    }

    // 生成普通世界掉落物，核验按低重力 g = 5.0 自由落体而非硬编码 20.0。
    let rev = st.world.revision(DROPS_ID).unwrap();
    st.world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 0,
            op: 1,
            expected_revision: rev,
            payload: b"spawn 3500 12000 3500 0 0 0 0 1 10000".to_vec(),
        })
        .unwrap();
    for _ in 0..5 {
        st.step_world().unwrap();
    }
    let (_, snap) = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap();
    let drop = snap.drops.first().expect("应存在测试掉落物");
    // 5 拍 × 50ms = 0.25s；初速为 0，预期竖直速度约 -5.0 * 0.25 = -1.25（绝非 -20.0 * 0.25 = -5.0）。
    let expected_vy = -5.0 * 0.25;
    assert!(
        (drop.vel[1] - expected_vy).abs() < 0.2,
        "服务端掉落物速度应匹配低重力 g=5.0：实得 {:.3}，期望 {:.3}",
        drop.vel[1],
        expected_vy
    );
}

#[test]
fn extra_dimension_inherits_gravity_table_independently() {
    let mut st = flat_host(&[], true);
    let orbit = DimensionId::parse("base:orbit").unwrap();
    st.set_dimension_gravity(orbit.as_str(), UniformGravity::zero());

    let names = base_names();
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(
        (*names).clone(),
        [(P0, Chunk::filled(AIR))].into(),
    ));
    let orbit_world = set
        .build(WorldConfig {
            tick_ms: 50,
            ..Default::default()
        })
        .unwrap();
    st.add_extra_dim_for_test(orbit.clone(), orbit_world, Default::default());

    assert_eq!(st.cur_dim_gravity_accel(), [0.0, -20.0, 0.0]);
    st.in_dim(&orbit, |st| {
        assert_eq!(st.cur_dim_gravity(), UniformGravity::zero());
        assert_eq!(st.wildlife.gravity(), [0.0, 0.0, 0.0]);
        assert_eq!(st.decks.dim_gravity_accel(), [0.0, 0.0, 0.0]);
        assert_eq!(st.space_drops.world_gravity(), Some([0.0, 0.0, 0.0]));
    })
    .unwrap();
}

#[test]
fn server_step_fleet_injects_ring_decks_for_real_contact() {
    // 旋转大环内甲板最低点位于 y = 4.0（高于地面 y = 0），悬空沙块从 (0, 6, 0) 落向内甲板。
    let start = BlockPos::new(0, 6, 0);
    let mut st = flat_host(&[(start, SAND)], false);
    st.enable_loose_bodies().unwrap();
    let shape = RingShape::legacy();
    let r_in = shape.inner_deck_radius();
    let ring = Ring {
        seat: Seat {
            at: [0.0, r_in + 4.0, 0.0],
            turn: Quat::IDENTITY,
        },
        drive: Drive::steady(0, 0.0, 1.0 / 30.0),
    };
    st.decks.add_ring(ring, &[]);

    let mut saw_ring_contact = false;
    for _ in 0..30 {
        st.world.advance(50).unwrap();
        st.step_nature().unwrap();
        st.step_fleet().unwrap();
        if let Some(yard) = st.decks.yard.as_ref() {
            if !yard.fleet.last_deck_contacts().is_empty() {
                saw_ring_contact = true;
                break;
            }
        }
    }
    assert!(
        saw_ring_contact,
        "服务端 step_fleet 必须向 Fleet 注入大环内甲板，使外层下落刚体与旋转内甲板发生真实接触"
    );
}
