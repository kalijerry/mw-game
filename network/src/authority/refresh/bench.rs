//! 随机命令一致性测试与 8,000 区块发布基准。

use super::tests::{build_fixture, make_drop, place};
use super::*;
use crate::authority::publish::build_publications;
use std::time::Instant;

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
        let prev_rev = st.next_scene_rev;
        let mut expected_dirty = BTreeSet::new();
        if pick == 0 {
            let cx = (next_u64() % 6) as i32;
            let lx = (next_u64() % 16) as i32;
            let ly = (next_u64() % 16) as i32;
            let lz = (next_u64() % 16) as i32;
            expected_dirty.insert(place(&mut st, cx * 16 + lx, ly, lz, op));
            op += 1;
        } else if pick == 1 {
            let cx = (next_u64() % 6) as i32;
            expected_dirty.insert(ChunkPos::new(cx, 0, 0));
            shared.lock().unwrap().drops.push(make_drop(
                next_id,
                [(cx * 16 + 2) as f32, 1.0, 2.0],
                (next_u64() % 2) as u32,
                (next_u64() % 8 + 1) as u32,
            ));
            next_id += 1;
            st.world.step().unwrap();
        } else {
            let mut g = shared.lock().unwrap();
            if !g.drops.is_empty() {
                let idx = (next_u64() as usize) % g.drops.len();
                let old_cx = (g.drops[idx].pos[0] / 16.0).floor() as i32;
                expected_dirty.insert(ChunkPos::new(old_cx, 0, 0));
                if next_u64() % 2 == 0 {
                    let cx = (next_u64() % 6) as i32;
                    g.drops[idx].pos[0] = (cx * 16 + 3) as f32;
                    expected_dirty.insert(ChunkPos::new(cx, 0, 0));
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
            let terrain = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID).unwrap().1;
            let snap = shared.lock().unwrap().clone();
            let guard = st.publications.read().unwrap();
            for &pos in &positions {
                let (check, _) = build_publications(
                    &BTreeSet::from([pos]),
                    expected_rev[&pos],
                    &terrain.chunks,
                    Some(&snap),
                    &st.blocks,
                    &st.items,
                    true,
                )
                .unwrap();
                assert_eq!(
                    guard[&pos].reply([0; 32]),
                    check[&pos].reply([0; 32]),
                    "mismatch at {pos:?}"
                );
            }
        }
    }
}

#[test]
#[ignore]
fn optimized_publish_bench() {
    let mut positions = BTreeSet::new();
    for x in 0..20 {
        for y in 0..20 {
            for z in 0..20 {
                positions.insert(ChunkPos::new(x, y, z));
            }
        }
    }
    let drops = (0..1000u64)
        .map(|i| {
            make_drop(
                i + 1,
                [
                    ((i % 20) as f32) * 16.0 + 2.0,
                    (((i / 400) % 20) as f32) * 16.0 + 1.0,
                    (((i / 20) % 20) as f32) * 16.0 + 2.0,
                ],
                0,
                1,
            )
        })
        .collect();
    let (mut st, _) = build_fixture(&positions, drops);
    place(&mut st, 1, 2, 3, 1);
    let t0 = Instant::now();
    let edited = refresh_publications(&mut st).unwrap();
    let edit_ms = t0.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(edited, 1);

    let ticks = 100;
    let mut total_tick = std::time::Duration::ZERO;
    let mut tick_encoded = 0usize;
    for _ in 0..ticks {
        st.world.step().unwrap();
        let t = Instant::now();
        tick_encoded += refresh_publications(&mut st).unwrap();
        total_tick += t.elapsed();
    }
    let avg_tick_ms = total_tick.as_secs_f64() * 1000.0 / ticks as f64;
    println!(
        "AFTER: chunks=8000 drops=1000 edit_1_block={edit_ms:.3} ms (encoded={edited}), stationary_drop_tick={avg_tick_ms:.3} ms (avg over {ticks} ticks, encoded={tick_encoded})"
    );
}
