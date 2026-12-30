//! 爆炸这类跨区块的成批改动：画面整批换上，换上之前保留旧画面，不露缺网格的区块。
mod common;
use common::{settle, streamer, Shown};
use mw_coord::Coord;
use mw_world::{BlockPos, ChunkPos, LocalPos, Registry, AIR};
use mw_worldgen::Palette;
use std::collections::{BTreeMap, HashSet};
use std::time::{Duration, Instant};

const START: BlockPos = BlockPos::new(8, 70, 8);

#[test]
fn a_crater_across_chunks_appears_in_one_frame() {
    let mut reg = Registry::new();
    Palette::register(&mut reg).unwrap();
    for threads in [1, 3] {
        let mut s = streamer(9, threads, 3, 3);
        let mut shown = Shown::default();
        settle(&mut s, START, &mut shown);
        // 从地表往下挖一个跨八个以上区块的坑，坑底原来是整个埋着、没有网格的区块。
        let mut edits: BTreeMap<ChunkPos, Vec<(LocalPos, mw_world::BlockId)>> = BTreeMap::new();
        for x in -10..26 {
            for y in 20..90 {
                for z in -10..26 {
                    let p = BlockPos::new(x, y, z);
                    edits.entry(p.chunk()).or_default().push((p.local(), AIR));
                }
            }
        }
        // 原本就全是空气的区块没有改动，不算在内。
        edits.retain(|&chunk, cells| s.world_mut().edit_chunk(chunk, cells, &reg) > 0);
        s.swap_together();
        let touched: HashSet<[Coord; 3]> = edits.keys().map(|c| [c.x, c.y, c.z]).collect();
        let before: HashSet<[Coord; 3]> = shown.meshes.keys().copied().collect();
        let start = Instant::now();
        let first = loop {
            let u = s.update(START);
            let changed: HashSet<[Coord; 3]> = u
                .meshes
                .iter()
                .map(|m| {
                    m.key
                        .map(|v| Coord::try_from(v).expect("区块键超出坐标范围"))
                })
                .chain(u.removed.iter().copied())
                .filter(|k| touched.contains(k))
                .collect();
            shown.apply(u);
            if !changed.is_empty() {
                break changed;
            }
            assert!(start.elapsed() < Duration::from_secs(60), "一直没换上");
            std::thread::sleep(Duration::from_millis(1));
        };
        assert!(!s.swap_pending(), "一帧里换完整批");
        settle(&mut s, START, &mut shown);
        // 最终有网格或被撤下的改动区块，第一次换上那一帧就已经都到了。
        let ended: Vec<_> = touched
            .iter()
            .filter(|k| before.contains(*k) || shown.meshes.contains_key(*k))
            .filter(|k| !first.contains(*k))
            .collect();
        assert!(
            ended.is_empty(),
            "threads={threads} 落在后面的区块 {ended:?}"
        );
    }
}

#[test]
fn edits_that_never_stop_still_reach_the_screen() {
    let mut reg = Registry::new();
    Palette::register(&mut reg).unwrap();
    let mut s = streamer(9, 2, 3, 3);
    let mut shown = Shown::default();
    settle(&mut s, START, &mut shown);
    // 像连锁爆炸那样每次更新都再挖一点，画面不能一直扣着不换。
    let (mut swaps, mut waited) = (0, 0);
    for i in 0..600 {
        let p = BlockPos::new(-20 + i % 40, 66 - i / 40, i % 7);
        s.world_mut().set_block_with(p, AIR, &reg);
        s.swap_together();
        let u = s.update(START);
        waited = if u.meshes.is_empty() && u.removed.is_empty() {
            waited + 1
        } else {
            swaps += 1;
            0
        };
        shown.apply(u);
        assert!(waited < 90, "第 {i} 次还没换上");
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(swaps > 5, "{swaps}");
    settle(&mut s, START, &mut shown);
    assert!(!s.swap_pending());
}

#[test]
fn empty_chunks_taken_by_a_batch_still_count_as_drawn() {
    let mut s = streamer(9, 2, 3, 3);
    let mut shown = Shown::default();
    // 刚进世界时，服务端发来的区块盖掉本地刚生成、还没建网格的那份，再整批换上。
    let start = Instant::now();
    let fresh = loop {
        let u = s.update(START);
        shown.apply(u);
        let fresh: Vec<_> = s
            .world()
            .loaded()
            .filter(|&c| !s.is_chunk_meshed(c))
            .filter(|&c| s.world().chunk(c).is_some_and(|c| c.is_empty()))
            .collect();
        if !fresh.is_empty() {
            break fresh;
        }
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "没等到还没建网格的空区块"
        );
    };
    for &pos in &fresh {
        let chunk = s.world().chunk(pos).cloned().expect("刚查到的区块");
        s.world_mut().insert_chunk(pos, chunk);
    }
    s.swap_together();
    assert!(s.swap_pending(), "空区块要进这一批");
    assert!(!s.is_idle(), "仍有整批画面待交换");
    // 整批一换上就查：之后的光照结果可能顺带把它重建一次，掩盖漏记。
    while s.swap_pending() {
        shown.apply(s.update(START));
        assert!(start.elapsed() < Duration::from_secs(60), "一直没换上");
        std::thread::sleep(Duration::from_millis(1));
    }
    for &pos in &fresh {
        assert!(s.is_chunk_meshed(pos), "{pos:?} 一直不算画好");
    }
    settle(&mut s, START, &mut shown);
    // 全画好时返回视距少一圈；有区块不算画好，远景会从它那里起画，盖住真方块。
    assert_eq!(s.drawn_reach([8.5, 8.5], 3..=6), 32.0);
}

#[test]
fn multi_frame_batch_dispatch_keeps_atomic_swap() {
    use mw_stream::{ChunkStreamer, StreamConfig};
    use mw_world::{BlockDef, BlockId, Chunk, ChunkSource, FaceCullMesher, Registry};
    use std::sync::Arc;

    struct Deferred;
    impl ChunkSource for Deferred {
        fn generate(&self, _: ChunkPos) -> Chunk {
            unreachable!()
        }
        fn try_generate(&self, _: ChunkPos) -> Option<Chunk> {
            None
        }
        fn deferred(&self) -> bool {
            true
        }
    }

    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let cfg = StreamConfig {
        radius_h: 4,
        radius_v: 3,
        threads: 2,
        max_snapshots: 2,
        ..StreamConfig::default()
    };
    let mut s = ChunkStreamer::new(
        Arc::new(Deferred),
        Arc::new(reg),
        Arc::new(FaceCullMesher),
        cfg,
    );
    let mut block = Chunk::default();
    block.set(LocalPos::new(2, 2, 2), BlockId(1));
    let keys: Vec<ChunkPos> = (-1..=1)
        .flat_map(|y| (-1..=1).flat_map(move |z| (-1..=1).map(move |x| ChunkPos::new(x, y, z))))
        .collect();
    let expected: HashSet<[Coord; 3]> = keys.iter().map(|c| [c.x, c.y, c.z]).collect();
    let mut shown = Shown::default();
    for pos in s.target_chunks(BlockPos::new(8, 8, 8)) {
        let c = if expected.contains(&[pos.x, pos.y, pos.z]) {
            block.clone()
        } else {
            Chunk::default()
        };
        s.world_mut().insert_chunk(pos, c);
    }
    settle(&mut s, BlockPos::new(8, 8, 8), &mut shown);
    let mut edited = block.clone();
    edited.set(LocalPos::new(3, 3, 3), BlockId(1));
    for &k in &keys {
        s.world_mut().insert_chunk(k, edited.clone());
    }
    s.swap_together();
    let deadline = Instant::now() + Duration::from_secs(60);
    let first = loop {
        let u = s.update(BlockPos::new(8, 8, 8));
        let changed: HashSet<[Coord; 3]> = u
            .meshes
            .iter()
            .map(|m| m.key.map(|v| Coord::try_from(v).expect("区块键超出范围")))
            .filter(|k| expected.contains(k))
            .collect();
        shown.apply(u);
        if !changed.is_empty() {
            break changed;
        }
        assert!(Instant::now() < deadline, "分帧批处理一直没换上");
        std::thread::sleep(Duration::from_millis(1));
    };
    assert_eq!(first, expected, "分帧派发的整批网格仍须在同一帧全部换上");
    assert!(!s.swap_pending());
}
