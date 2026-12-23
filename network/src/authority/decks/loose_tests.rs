//! 服务端无核心下落体与联机 `Playback` 接线测试。
use super::*;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainModule, TerrainSnapshot, TERRAIN_ID};
use mw_coord::coord;
use mw_fleet::{Catalog, Fleet, Playback, Tune, VehicleBlocks, VehicleFrame, VehicleView};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_space_store::Spaces;
use mw_world::{BlockId, BlockRegistry, Chunk, ChunkPos, LocalPos, NameTable};
use std::collections::BTreeMap;
use std::sync::Arc;

const AIR: BlockId = BlockId(0);
const STONE: BlockId = BlockId(1);
pub(super) const SAND: BlockId = BlockId(2);

fn test_names() -> Arc<NameTable> {
    Arc::new(NameTable::from_names(vec![
        "base:air".to_owned(),
        "base:stone".to_owned(),
        "base:sand".to_owned(),
        "base:torch_floor".to_owned(),
        "base:tnt".to_owned(),
    ]))
}

/// 造一个 3×3×3 已加载区块世界，`y = 0` 为石板地面。
pub(super) fn host_3x3(put: &[(BlockPos, BlockId)]) -> AuthorityState {
    let mut chunks: BTreeMap<ChunkPos, Chunk> = BTreeMap::new();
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
    let names = test_names();
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new((*names).clone(), chunks));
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
    st.enable_loose_bodies().unwrap();
    st
}

pub(super) fn block_at(st: &AuthorityState, p: BlockPos) -> BlockId {
    let (_, terrain) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID).unwrap();
    terrain.chunks[&p.chunk()].get(p.local())
}

pub(super) fn tick(st: &mut AuthorityState, ms: u64) {
    st.world.advance(ms).unwrap();
    st.step_nature().unwrap();
    st.step_fleet().unwrap();
}

fn frame_of(st: &AuthorityState, known: &[(u32, u64)]) -> VehicleFrame {
    let known: BTreeMap<u32, u64> = known.iter().copied().collect();
    let mut frame = VehicleFrame {
        now_ms: st.world.now_ms(),
        dim: st.cur_dim.as_str().to_owned(),
        ..VehicleFrame::default()
    };
    let Some(yard) = st.decks.yard.as_ref() else {
        return frame;
    };
    for key in yard.fleet.keys() {
        let Some(pose) = yard.fleet.pose(key) else {
            continue;
        };
        let Some((revision, space)) = st.decks.craft(key) else {
            continue;
        };
        let blocks = (known.get(&key.0) != Some(&revision)).then(|| {
            let mut b = VehicleBlocks::default();
            for (p, id) in space.cells() {
                let name = st.block_names[id.0 as usize].clone();
                let idx = match b.names.iter().position(|n| *n == name) {
                    Some(i) => i,
                    None => {
                        b.names.push(name);
                        b.names.len() - 1
                    }
                };
                b.cells.push(([p.x, p.y, p.z], idx as u16));
            }
            b
        });
        frame.vehicles.push(VehicleView {
            key: key.0,
            revision,
            core: yard.fleet.core(key).map(|p| [p.x, p.y, p.z]),
            heading: yard.fleet.heading(key).unwrap_or_default(),
            driver: None,
            levers: [0.0; 3],
            pose,
            blocks,
            telemetry: None,
        });
    }
    frame
}

#[test]
fn server_loose_sand_accelerates_lands_and_streams_via_playback() {
    let start = BlockPos::new(5, 10, 5);
    let rest = BlockPos::new(5, 1, 5);
    let mut st = host_3x3(&[(start, SAND)]);
    // 0 登记玩家时 everyone_owns 为 false，验证无核心下落体不受领地过滤阻挡。
    assert!(!st.grants.everyone_owns(rest.chunk()));

    let mut client_fleet = Fleet::new(Tune::default());
    let mut client_spaces = Spaces::default();
    let mut playback = Playback::default();
    let mut reg = mw_world::Registry::new();
    for n in ["base:stone", "base:sand", "base:torch_floor"] {
        reg.register(mw_world::BlockDef::solid(n, 0)).unwrap();
    }
    let catalog = Catalog::read(&reg, reg.len(), |_| false);

    let mut key = None;
    let mut ys = Vec::new();
    let mut client_ys = Vec::new();
    let mut stirred_on_land = false;
    for _ in 0..80 {
        tick(&mut st, 50);
        let frame = frame_of(&st, &playback.known());
        let stirred = playback.take(
            &mut client_fleet,
            &mut client_spaces,
            &catalog,
            &frame,
            &|name| reg.lookup(name),
        );
        playback.show(&mut client_fleet, 0.05);
        if key.is_none() {
            if let Some(k) = st.decks.yard.as_ref().and_then(|y| y.fleet.keys().next()) {
                assert_eq!(block_at(&st, start), AIR);
                assert!(st.decks.yard.as_ref().unwrap().fleet.core(k).is_none());
                assert!(
                    st.decks.craft(k).is_some(),
                    "新下落体须写入 decks.known 供查询下发"
                );
                key = Some(k);
            }
        }
        if let Some(k) = key {
            if let Some(pose) = st.decks.yard.as_ref().and_then(|y| y.fleet.pose(k)) {
                if pose.at[1] > 1.5 && pose.at[1] < 9.99 {
                    ys.push(pose.at[1]);
                }
                if let Some(cp) = client_fleet.shown(k) {
                    if cp.at[1] > 1.5 && cp.at[1] < 9.99 {
                        client_ys.push(cp.at[1]);
                    }
                }
            } else {
                stirred_on_land = stirred.contains(&rest.chunk());
                break;
            }
        }
    }
    assert!(key.is_some(), "服务端应把沙块交给车队下落");
    assert!(ys.len() >= 6, "下落途中应有足够采样，实得 {}", ys.len());
    for pair in ys.windows(2) {
        assert!(pair[1] <= pair[0], "服务端下落高度不应上升");
    }
    let mid = ys.len() / 2;
    assert!(
        ys[mid] - ys[ys.len() - 1] > (ys[0] - ys[mid]) * 1.2,
        "服务端下落应加速"
    );
    assert!(
        !client_ys.is_empty(),
        "联机客户端 Playback 应显示无核心下落体"
    );
    for pair in client_ys.windows(2) {
        assert!(pair[1] <= pair[0], "客户端插值高度不应上升");
    }
    assert!(stirred_on_land, "落地移除后 Playback 应提示重取落点区块");
    assert_eq!(block_at(&st, start), AIR);
    assert_eq!(block_at(&st, rest), SAND, "停稳后及时放回地面格");
}

#[test]
fn server_busy_defers_to_rigid_body_once_slots_free_and_respects_retry_cap() {
    // 1. 填满 LOOSE_MOST 个占位无核心下落体，迫使额外沙块收到 Stop::Busy 后先走 defer_loose。
    let mut put = Vec::new();
    for i in 0..mw_fleet::LOOSE_MOST {
        let p = BlockPos::new(coord(i as i32 % 16), 3, coord((i as i32 / 16) + 2));
        put.push((p, SAND));
    }
    let mut st = host_3x3(&put);
    for i in 0..mw_fleet::LOOSE_MOST {
        let p = BlockPos::new(coord(i as i32 % 16), 3, coord((i as i32 / 16) + 2));
        st.launch_loose(vec![vec![([p.x, p.y, p.z], SAND)]])
            .unwrap();
    }
    let extra = BlockPos::new(5, 6, 1);
    let rev = st.world.revision(TERRAIN_ID).unwrap();
    st.world
        .submit(mw_runtime::RawCmd {
            target: TERRAIN_ID.into(),
            player: 0,
            op: rev + 1,
            expected_revision: rev,
            payload: b"place 5 6 1 base:sand".to_vec(),
        })
        .unwrap();
    st.mark_chunk_dirty(extra.chunk());
    st.launch_loose(vec![vec![([extra.x, extra.y, extra.z], SAND)]])
        .unwrap();

    // 配额未释放前不会立刻退化成逐格离散下落。
    st.world.advance(60).unwrap();
    st.step_physics().unwrap();
    assert_eq!(block_at(&st, extra), SAND, "瞬态 Busy 不应立刻退化逐格落格");
    assert_eq!(block_at(&st, extra.offset([0, -1, 0])), AIR);

    // 推进车队让前批落地释放配额后，extra 自动经刚体下落并最终落到地面。
    let mut extra_used_rigid = false;
    let initial_keys: std::collections::BTreeSet<_> =
        st.decks.yard.as_ref().unwrap().fleet.keys().collect();
    for _ in 0..80 {
        tick(&mut st, 50);
        if let Some(yard) = st.decks.yard.as_ref() {
            if yard.fleet.keys().any(|k| !initial_keys.contains(&k)) {
                extra_used_rigid = true;
            }
        }
        if block_at(&st, BlockPos::new(5, 1, 1)) == SAND
            && st.decks.yard.as_ref().unwrap().fleet.is_empty()
        {
            break;
        }
    }
    assert!(extra_used_rigid, "配额释放后 extra 应经刚体物理下落");
    assert_eq!(block_at(&st, extra), AIR);
    assert_eq!(block_at(&st, BlockPos::new(5, 1, 1)), SAND);

    // 2. 若持续被阻塞超过 MAX_LOOSE_DEFERS 且配额一直不释放，仍能自动回退逐格兜底不卡死。
    let mut stuck_put = Vec::new();
    for i in 0..mw_fleet::LOOSE_MOST {
        let p = BlockPos::new(coord(i as i32 % 16), 12, coord((i as i32 / 16) + 2));
        stuck_put.push((p, SAND));
    }
    let mut st2 = host_3x3(&stuck_put);
    for i in 0..mw_fleet::LOOSE_MOST {
        let p = BlockPos::new(coord(i as i32 % 16), 12, coord((i as i32 / 16) + 2));
        st2.launch_loose(vec![vec![([p.x, p.y, p.z], SAND)]])
            .unwrap();
    }
    let cap_pos = BlockPos::new(5, 4, 1);
    let rev2 = st2.world.revision(TERRAIN_ID).unwrap();
    st2.world
        .submit(mw_runtime::RawCmd {
            target: TERRAIN_ID.into(),
            player: 0,
            op: rev2 + 1,
            expected_revision: rev2,
            payload: b"place 5 4 1 base:sand".to_vec(),
        })
        .unwrap();
    st2.mark_chunk_dirty(cap_pos.chunk());
    for _ in 0..(usize::from(mw_mod_voxel_sim::MAX_LOOSE_DEFERS) + 6) {
        st2.world.advance(60).unwrap();
        st2.step_physics().unwrap();
    }
    assert_eq!(
        block_at(&st2, cap_pos),
        AIR,
        "超过重试上限后应自动兜底离开原格"
    );
}
