//! 随机一致性、双脏集隔离、真实 `DropsModule` 静止掉落物与多线程预算一致性测试。

use super::tests::{build_fixture, make_drop, place};
use super::*;
use crate::authority::boundary::save_boundary_with;
use crate::authority::publish::build_publications;
use crate::authority::terrain::TerrainModule;
use mw_coord::{coord, Coord};
use mw_mod_drops::{DropsModule, DROPS_ID};
use mw_runtime::{ModuleSet, RawCmd, WorldConfig};
use mw_save::{ChunkStore, SaveError, StateStore};
use mw_world::{BlockId, Chunk, LocalPos, NameTable};
use std::sync::RwLock;
mod build_real_drops_state_ops;

struct FailingStore {
    chunks: BTreeMap<ChunkPos, Chunk>,
    states: BTreeMap<String, Vec<u8>>,
    fail_flush: bool,
}

impl FailingStore {
    fn new(fail_flush: bool) -> Self {
        Self {
            chunks: BTreeMap::new(),
            states: BTreeMap::new(),
            fail_flush,
        }
    }
}

impl ChunkStore for FailingStore {
    fn get(&mut self, pos: ChunkPos) -> Result<Option<Chunk>, SaveError> {
        Ok(self.chunks.get(&pos).cloned())
    }
    fn put(&mut self, pos: ChunkPos, chunk: &Chunk) {
        self.chunks.insert(pos, chunk.clone());
    }
    fn flush(&mut self) -> Result<(), SaveError> {
        if self.fail_flush {
            Err(SaveError::Io(std::io::Error::other(
                "simulated flush failure",
            )))
        } else {
            Ok(())
        }
    }
}

impl StateStore for FailingStore {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        Ok(self.states.get(domain).cloned())
    }
    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.states.insert(domain.to_owned(), bytes.to_vec());
        Ok(())
    }
}

#[test]
fn random_command_sequence_matches_full_rebuild_byte_for_byte() {
    let positions: BTreeSet<ChunkPos> = (0..6).map(|x| ChunkPos::new(x, 0, 0)).collect();
    let (mut st, shared) = build_fixture(&positions, Vec::new());
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut next_u64 = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let mut op = 1u64;
    let mut next_id = 1u64;
    let mut expected_rev: BTreeMap<ChunkPos, u64> = positions.iter().map(|&p| (p, 1)).collect();
    for _ in 0..40 {
        let pick = next_u64() % 3;
        let prev_rev = st.online.next_scene_rev;
        let mut expected_dirty = BTreeSet::new();
        if pick == 0 {
            let cx = (next_u64() % 6) as i32;
            let lx = (next_u64() % 16) as i32;
            let ly = (next_u64() % 16) as i32;
            let lz = (next_u64() % 16) as i32;
            expected_dirty.insert(place(
                &mut st,
                coord(cx * 16 + lx),
                coord(ly),
                coord(lz),
                op,
            ));
            op += 1;
        } else if pick == 1 {
            let cx = (next_u64() % 6) as i32;
            expected_dirty.insert(ChunkPos::new(coord(cx), 0, 0));
            let mut drop = make_drop(
                next_id,
                [f64::from(cx * 16 + 2), 1.0, 2.0],
                (next_u64() % 2) as u32,
                (next_u64() % 8 + 1) as u32,
            );
            drop.flags = mw_mod_drops::FLAG_SLEEPING;
            shared.lock().unwrap().drops.push(drop);
            next_id += 1;
            st.world.step().unwrap();
        } else {
            let mut g = shared.lock().unwrap();
            if !g.drops.is_empty() {
                let idx = (next_u64() as usize) % g.drops.len();
                let old_cx = (g.drops[idx].pos[0] / 16.0).floor() as Coord;
                expected_dirty.insert(ChunkPos::new(old_cx, 0, 0));
                if next_u64() % 2 == 0 {
                    let cx = (next_u64() % 6) as i32;
                    g.drops[idx].pos[0] = f64::from(cx * 16 + 3);
                    expected_dirty.insert(ChunkPos::new(coord(cx), 0, 0));
                } else {
                    g.drops.swap_remove(idx);
                }
            }
            drop(g);
            st.world.step().unwrap();
        }
        let changed = refresh_publications(&mut st).unwrap();
        assert_eq!(changed, expected_dirty.len());
        if changed > 0 {
            for &pos in &expected_dirty {
                expected_rev.insert(pos, prev_rev);
            }
            let terrain = st
                .world
                .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
                .unwrap()
                .1;
            let snap = shared.lock().unwrap().clone();
            let guard = st.publications.read().unwrap();
            for &pos in &positions {
                let (check, _) = build_publications(
                    &BTreeSet::from([pos]),
                    (expected_rev[&pos], 0),
                    &terrain.chunks,
                    Some(&snap),
                    &st.catalog.blocks,
                    &st.catalog.items,
                    true,
                )
                .unwrap();
                assert_eq!(
                    guard[&pos].reply_for_test([0; 32]),
                    check[&pos].reply_for_test([0; 32]),
                    "mismatch at {pos:?}"
                );
            }
        }
    }
}

#[test]
fn alternating_refresh_and_save_boundary_decouple_dirty_sets() {
    let p0 = ChunkPos::new(0, 0, 0);
    let p1 = ChunkPos::new(1, 0, 0);
    let (mut st, _) = build_fixture(&BTreeSet::from([p0, p1]), Vec::new());

    // 先刷新发布，仅清空 publish_dirty，dirty_chunks 必须保留。
    place(&mut st, 1, 2, 3, 1);
    assert_eq!(refresh_publications(&mut st).unwrap(), 1);
    assert!(st.publish_dirty.is_empty());
    assert_eq!(st.dirty_chunks, BTreeSet::from([p0]));

    // 再修改 p1，模拟 flush 失败：dirty_chunks 保留，publish_dirty 仍可正常发布。
    place(&mut st, 17, 2, 3, 2);
    let mut store = FailingStore::new(true);
    assert!(save_boundary_with(
        &st.dim.world,
        &st.online.sessions,
        &mut st.dim.dirty_chunks,
        &mut store
    )
    .is_err());
    assert_eq!(st.dirty_chunks, BTreeSet::from([p0, p1]));
    assert_eq!(st.publish_dirty, BTreeSet::from([p1]));

    assert_eq!(refresh_publications(&mut st).unwrap(), 1);
    assert!(st.publish_dirty.is_empty());
    assert_eq!(st.dirty_chunks, BTreeSet::from([p0, p1]));

    // flush 恢复后落盘成功，清空 dirty_chunks 且两次编辑均已写入存储。
    store.fail_flush = false;
    save_boundary_with(
        &st.dim.world,
        &st.online.sessions,
        &mut st.dim.dirty_chunks,
        &mut store,
    )
    .unwrap();
    assert!(st.dirty_chunks.is_empty());
    assert_eq!(store.chunks[&p0].get(LocalPos::new(1, 2, 3)), BlockId(1));
    assert_eq!(store.chunks[&p1].get(LocalPos::new(1, 2, 3)), BlockId(1));

    // 先落盘再发布：dirty_chunks 清空不影响 publish_dirty。
    place(&mut st, 2, 2, 2, 3);
    save_boundary_with(
        &st.dim.world,
        &st.online.sessions,
        &mut st.dim.dirty_chunks,
        &mut store,
    )
    .unwrap();
    assert!(st.dirty_chunks.is_empty());
    assert_eq!(st.publish_dirty, BTreeSet::from([p0]));
    assert_eq!(refresh_publications(&mut st).unwrap(), 1);
    assert!(st.publish_dirty.is_empty());
}
