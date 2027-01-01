//! `mw-stream` 核心接线集成测试：干净区块缓存、槽位映射、撤回与重建、视距与高坐标、跨线程确定性。

use mw_coord::{coord, Coord};
use mw_scene::voxel::ChunkMesh;
use mw_stream::{
    cover_reach, cover_rings, mesh_part, registry_fingerprint, ChunkStreamer, CleanChunkCache,
    SharedCleanCache, StreamConfig, StreamUpdate,
};
use mw_world::{
    BlockDef, BlockId, BlockPos, Chunk, ChunkPos, ChunkSource, FaceCullMesher, LocalPos, MeshData,
    Registry, CHUNK_SIZE,
};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

const MAX_SETTLE_ITERS: usize = 20_000;
const CHUNK_W: Coord = CHUNK_SIZE as Coord;

struct SteppedFloor {
    calls: AtomicUsize,
}

impl SteppedFloor {
    fn new() -> Self {
        Self {
            calls: AtomicUsize::new(0),
        }
    }
    fn calls(&self) -> usize {
        self.calls.load(Ordering::Relaxed)
    }
}

impl ChunkSource for SteppedFloor {
    fn generate(&self, pos: ChunkPos) -> Chunk {
        self.calls.fetch_add(1, Ordering::Relaxed);
        let mut chunk = Chunk::default();
        if pos.y == coord(0) {
            let even = (pos.x.rem_euclid(2) + pos.z.rem_euclid(2)).rem_euclid(2) == 0;
            let top = if even { 1u8 } else { 2u8 };
            for (x, z) in (0..16u8).flat_map(|x| (0..16u8).map(move |z| (x, z))) {
                for y in 0..top {
                    chunk.set(LocalPos::new(x, y, z), BlockId(1));
                }
            }
        } else if pos.y == coord(1) {
            chunk.set(LocalPos::new(8, 0, 8), BlockId(1));
        }
        chunk
    }
}

fn stone_registry() -> Registry {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    reg
}

fn make_streamer(
    source: Arc<dyn ChunkSource + Send + Sync>,
    threads: usize,
    radius_h: i32,
    radius_v: i32,
) -> ChunkStreamer {
    let c = StreamConfig {
        threads,
        radius_h,
        radius_v,
        clean_cache_bytes: 0,
        ..StreamConfig::default()
    };
    ChunkStreamer::new(
        source,
        Arc::new(stone_registry()),
        Arc::new(FaceCullMesher),
        c,
    )
}

#[derive(Default)]
struct Shown {
    meshes: HashMap<[Coord; 3], ChunkMesh>,
}

impl Shown {
    fn apply(&mut self, update: StreamUpdate) {
        for mesh in update.meshes {
            let key = mesh.key.map(|v| Coord::try_from(v).expect("key in Coord"));
            if let Some(prev) = self.meshes.get(&key) {
                assert!(mesh.revision > prev.revision, "mesh revision must grow");
            }
            self.meshes.insert(key, mesh);
        }
        for key in update.removed {
            self.meshes.remove(&key);
        }
    }
}

fn settle(streamer: &mut ChunkStreamer, eye: BlockPos, shown: &mut Shown) {
    for _ in 0..MAX_SETTLE_ITERS {
        shown.apply(streamer.update(eye));
        if streamer.is_idle() {
            shown.apply(streamer.update(eye));
            if streamer.is_idle() {
                return;
            }
        }
        std::thread::yield_now();
    }
    panic!("stream did not settle: {:?}", streamer.stats());
}

type VertSig = ([u32; 3], u8, u16, u8, u8, u8, u8, [u32; 2]);

fn sigs(mesh: &ChunkMesh) -> Vec<VertSig> {
    mesh.opaque
        .vertices
        .iter()
        .map(|v| {
            (
                v.pos.map(f32::to_bits),
                v.normal,
                v.tile,
                v.ao,
                v.sky_light,
                v.block_light,
                v.flags,
                v.uv().map(f32::to_bits),
            )
        })
        .collect()
}

#[test]
fn clean_cache_round_trips_unloaded_chunks_and_isolates_dim_seed_and_registry() {
    let source = Arc::new(SteppedFloor::new());
    let shared = SharedCleanCache::new(1024 * 1024);
    let mut s = make_streamer(source.clone(), 1, 1, 1);
    s.bind_clean_cache("overworld", 42, &shared);

    let origin = ChunkPos::new(coord(1_000_000), coord(0), coord(-1_000_000));
    let far = ChunkPos::new(coord(1_000_040), coord(0), coord(-1_000_040));
    let mut shown = Shown::default();
    settle(&mut s, origin.origin(), &mut shown);
    assert!(s.is_chunk_loaded(origin) && s.is_chunk_meshed(origin));
    let calls_first = source.calls();

    // 走远触发干净区块卸载进共享缓存，再返回验证命中。
    settle(&mut s, far.origin(), &mut shown);
    assert!(s.clean_cache_stats().inserts > 0 && s.clean_cache_stats().entries > 0);
    let calls_before_return = source.calls();
    settle(&mut s, origin.origin(), &mut shown);
    assert!(s.clean_cache_stats().hits > 0);
    assert!(source.calls() - calls_before_return < calls_first);

    // 切换 overworld 种子仅失效 overworld；注册表指纹变化清空全部维度。
    let nether: Arc<str> = Arc::from("nether");
    let fp = registry_fingerprint(&stone_registry());
    shared.with(|c| {
        c.bind_context(&nether, 7, fp);
        assert!(c.insert(&nether, origin, Chunk::filled(BlockId(1))));
    });
    s.set_clean_cache_dim("overworld", 99);
    assert!(shared.with(|c| c.contains("nether", origin)));

    let mut extended = stone_registry();
    extended.register(BlockDef::solid("base:dirt", 2)).unwrap();
    s.sync_clean_cache_registry(&extended);
    assert_eq!(s.clean_cache_stats().entries, 0);
    assert!(!shared.with(|c| c.contains("nether", origin)));
}

#[test]
fn clean_cache_lru_peek_and_extreme_coord_keys() {
    let dim: Arc<str> = Arc::from("prime");
    let edge = Coord::MAX / CHUNK_W;
    let p_a = ChunkPos::new(edge, coord(0), -edge);
    let p_b = ChunkPos::new(edge - coord(1), coord(0), -edge);
    let p_c = ChunkPos::new(-edge, coord(0), edge);

    let mut cache = CleanChunkCache::new(1024 * 1024);
    assert!(cache.insert(&dim, p_a, Chunk::filled(BlockId(1))));
    assert!(cache.insert(&dim, p_b, Chunk::filled(BlockId(1))));
    cache.set_budget(cache.used_bytes());

    assert!(cache.peek("prime", p_a).is_some());
    assert!(cache.insert(&dim, p_c, Chunk::filled(BlockId(1))));
    assert!(cache.contains("prime", p_a) && !cache.contains("prime", p_b));
    assert!(cache.contains("prime", p_c));
    assert_eq!(cache.stats().evictions, 1);

    let misses = cache.stats().misses;
    assert!(cache.remove("prime", p_c));
    assert_eq!(cache.stats().misses, misses);
    assert!(cache.take("prime", p_c).is_none());
    assert_eq!(cache.stats().misses, misses + 1);

    cache.set_budget(0);
    assert!(cache.is_empty() && cache.used_bytes() == 0);
}

#[test]
fn custom_slot_map_and_mesh_part_propagate_to_streamed_meshes() {
    let empty = mesh_part(
        &MeshData::default(),
        &|t| u16::try_from(t + 9).unwrap(),
        Some(0.05),
    );
    assert!(empty.is_empty() && empty.is_valid());

    let mut s = make_streamer(Arc::new(SteppedFloor::new()), 1, 0, 1)
        .with_slots(Arc::new(|tex| u16::try_from(tex + 7).unwrap()));
    let origin = ChunkPos::new(coord(200_000), coord(0), coord(-200_000));
    let mut shown = Shown::default();
    settle(&mut s, origin.origin(), &mut shown);
    let mesh = &shown.meshes[&[origin.x, origin.y, origin.z]];
    assert!(!mesh.opaque.vertices.is_empty());
    assert!(mesh.opaque.vertices.iter().all(|v| v.tile == 8));
}

#[test]
fn withdraw_remesh_revoke_and_redraw_from_wiring() {
    let mut s = make_streamer(Arc::new(SteppedFloor::new()), 1, 1, 1);
    let origin = ChunkPos::new(coord(-500_000), coord(0), coord(500_000));
    let mut shown = Shown::default();
    settle(&mut s, origin.origin(), &mut shown);
    let initial = shown.meshes.len();
    assert!(initial > 0);

    assert_eq!(s.withdraw_meshes().len(), initial);
    assert!(s.is_chunk_loaded(origin) && !s.draws(origin));

    s.remesh_all();
    settle(&mut s, origin.origin(), &mut shown);
    assert!(s.is_chunk_meshed(origin) && s.draws(origin));

    let upper = ChunkPos::new(origin.x, coord(1), origin.z);
    let upper_rev = shown.meshes[&[upper.x, upper.y, upper.z]].revision;
    s.redraw_from(CHUNK_SIZE * 2 - 1);
    settle(&mut s, origin.origin(), &mut shown);
    assert!(shown.meshes[&[upper.x, upper.y, upper.z]].revision > upper_rev);

    s.revoke(origin);
    assert!(s.take_revoked().contains(&[origin.x, origin.y, origin.z]));
    assert!(!s.is_chunk_loaded(origin));
    s.revoke_all();
    assert!(!s.take_revoked().is_empty() && !s.is_chunk_loaded(upper));
}

#[test]
fn view_cover_bushy_config_and_target_chunks_at_high_coord() {
    let view_cfg = StreamConfig::for_view(16, 6, true);
    assert_eq!(view_cfg.radius_h, 16);
    assert!(view_cfg.early_far_lod && !view_cfg.lod.is_empty());

    let rings = cover_rings(9);
    assert_eq!(rings, [9, 6, 4]);
    assert_eq!(cover_reach(&rings, 1), 8 * CHUNK_SIZE);

    let mut s = make_streamer(Arc::new(SteppedFloor::new()), 1, 3, 2);
    assert_eq!(s.view_radii(), (3, 2));
    s.set_bushy(3);
    s.set_cover(rings);
    s.set_carpet(true);
    assert_eq!(s.bushy_radius(), 3);
    assert_eq!(s.cover_rings(), rings);

    let far = ChunkPos::new(coord(500_000_000), coord(0), coord(-500_000_000));
    let before = s.target_chunks(far.origin());
    assert!(before.contains(&far));
    s.set_view(1, 1);
    s.set_vertical(0);
    assert_eq!(s.view_radii(), (2, 1));
    let after = s.target_chunks(far.origin());
    assert!(after.contains(&far) && after.len() < before.len());
    assert!(after.iter().all(|p| (p.y - far.y).abs() <= coord(1)));
}

#[test]
fn deterministic_meshes_across_thread_counts_at_high_coord() {
    let origin = ChunkPos::new(coord(1_000_000_000), coord(0), coord(-1_000_000_000));
    let run = |threads: usize| {
        let mut s = make_streamer(Arc::new(SteppedFloor::new()), threads, 1, 1);
        let mut shown = Shown::default();
        settle(&mut s, origin.origin(), &mut shown);
        shown
    };

    let single = run(1);
    let dual = run(2);
    assert_eq!(single.meshes.len(), dual.meshes.len());
    for (key, m1) in &single.meshes {
        let m2 = &dual.meshes[key];
        assert_eq!(m1.opaque.indices.len(), m2.opaque.indices.len());
        assert_eq!(m1.translucent.indices.len(), m2.translucent.indices.len());
        assert_eq!(sigs(m1), sigs(m2), "opaque vertices diverged for {key:?}");
    }
}
