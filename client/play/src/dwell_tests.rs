//! 单机停留留存测试：阈值的元数据持久化、桩生成器读档验证、与体积测量。

use mw_save::{ChunkStore, DirStore, SavedSource, WorldMeta};
use mw_stream::{ChunkStreamer, StreamConfig};
use mw_world::dwell::{decode_threshold_ms, RECORD_KEY};
use mw_world::{
    BlockDef, BlockId, BlockPos, Chunk, ChunkPos, ChunkSource, Coord, DwellTracker, FaceCullMesher,
    Registry, DEFAULT_DWELL_MS,
};
use mw_worldgen::{find_spawn, Palette, SpawnPreset, WorldGen};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

struct CountingSource {
    fill: BlockId,
    calls: Arc<Mutex<BTreeMap<ChunkPos, usize>>>,
}

impl ChunkSource for CountingSource {
    fn generate(&self, pos: ChunkPos) -> Chunk {
        *self.calls.lock().unwrap().entry(pos).or_insert(0) += 1;
        Chunk::filled(self.fill)
    }
}

fn temp_dir(tag: &str) -> std::path::PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("mw-dwell-{tag}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn test_reg() -> Arc<Registry> {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    Arc::new(reg)
}

#[test]
fn singleplayer_custom_threshold_persists_in_world_meta() {
    let dir = temp_dir("meta");
    let reg = test_reg();
    let saved = |s: &DirStore| {
        s.meta()
            .records
            .get(RECORD_KEY)
            .and_then(|raw| decode_threshold_ms(raw))
            .unwrap_or(DEFAULT_DWELL_MS)
    };
    assert_eq!(crate::dwell::read_threshold(None), DEFAULT_DWELL_MS);
    let mut store = DirStore::create(&dir, &*reg, WorldMeta::default()).unwrap();
    assert_eq!(saved(&store), DEFAULT_DWELL_MS);
    crate::dwell::stage_threshold(&mut store, 15_000).unwrap();
    drop(store);

    let reopened = DirStore::open_readonly(&dir, &*reg).unwrap();
    assert_eq!(saved(&reopened), 15_000);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stub_generator_proves_retained_chunk_reloads_from_save() {
    let dir = temp_dir("stub");
    let reg = test_reg();
    let calls = Arc::new(Mutex::new(BTreeMap::new()));
    let store = DirStore::create(&dir, &*reg, WorldMeta::default()).unwrap();
    let src = Arc::new(SavedSource::new(
        CountingSource {
            fill: BlockId(1),
            calls: Arc::clone(&calls),
        },
        store,
    ));
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 0,
        threads: 1,
        ..StreamConfig::default()
    };
    let mut streamer = ChunkStreamer::new(
        src.clone(),
        reg.clone(),
        Arc::new(FaceCullMesher),
        cfg.clone(),
    );
    let mut dwell = DwellTracker::new(DEFAULT_DWELL_MS);

    let retained_pos = ChunkPos::new(0, 0, 0);
    let unretained_pos = ChunkPos::new(1, 0, 0);
    // 载入两块（首次均走桩生成器）。
    streamer
        .world_mut()
        .insert_chunk(retained_pos, src.generate(retained_pos));
    streamer
        .world_mut()
        .insert_chunk(unretained_pos, src.generate(unretained_pos));
    assert_eq!(calls.lock().unwrap().get(&retained_pos), Some(&1));
    assert_eq!(calls.lock().unwrap().get(&unretained_pos), Some(&1));

    // 只在远离 unretained_pos 的位置 (-1,0,0) 停留满 120s，覆盖 retained_pos 但不覆盖 unretained_pos。
    let far_center = ChunkPos::new(-1, 0, 0);
    let newly = dwell.advance_loaded("base:overworld", &[far_center], DEFAULT_DWELL_MS, |p| {
        streamer.world().is_loaded(p)
    });
    assert_eq!(newly, vec![retained_pos]);
    streamer.world_mut().mark_modified(retained_pos);

    // 卸载并落盘（模拟离开视野）：retained_pos 写入存档，unretained_pos 不写入。
    let modified = streamer.take_modified();
    assert_eq!(modified.len(), 1);
    assert_eq!(modified[0].0, retained_pos);
    src.with_store(|s| {
        for (p, c) in &modified {
            s.put(*p, c);
        }
        s.flush().unwrap();
    });
    streamer.world_mut().remove_chunk(retained_pos);
    streamer.world_mut().remove_chunk(unretained_pos);

    // 重新载入两块：retained_pos 命中存档不再调用桩生成器，unretained_pos 仍调用桩生成器。
    let _ = src.generate(retained_pos);
    let _ = src.generate(unretained_pos);
    assert_eq!(calls.lock().unwrap().get(&retained_pos), Some(&1));
    assert_eq!(calls.lock().unwrap().get(&unretained_pos), Some(&2));

    let check = DirStore::open_readonly(&dir, &*reg).unwrap();
    assert!(check.read_checked(retained_pos).unwrap().is_some());
    assert!(check.read_checked(unretained_pos).unwrap().is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[ignore = "30 分钟存档体积基准，手动运行：cargo test -p mw-play --release dwell_30min_size_benchmark -- --ignored --nocapture"]
fn dwell_30min_size_benchmark() {
    fn dir_stats(dir: &std::path::Path) -> (usize, u64) {
        let mut files = 0usize;
        let mut bytes = 0u64;
        if let Ok(rd) = std::fs::read_dir(dir) {
            for entry in rd.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    let (f, b) = dir_stats(&path);
                    files += f;
                    bytes += b;
                } else if path.extension().and_then(|e| e.to_str()) == Some("mwr")
                    || path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.contains(".r."))
                {
                    files += 1;
                    bytes += entry.metadata().map(|m| m.len()).unwrap_or(0);
                }
            }
        }
        (files, bytes)
    }

    let base_dir = temp_dir("bench-base");
    let dwell_dir = temp_dir("bench-dwell");
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };

    for (enabled, dir) in [(false, &base_dir), (true, &dwell_dir)] {
        let mut reg = Registry::new();
        let palette = Palette::register(&mut reg).unwrap();
        let reg = Arc::new(reg);
        let gen = WorldGen::standard(2026, palette);
        let spawn = find_spawn(&gen, &SpawnPreset::default()).unwrap();
        let meta = WorldMeta {
            seed: 2026,
            ..WorldMeta::default()
        };
        let store = DirStore::create(dir, &*reg, meta).unwrap();
        let src = Arc::new(SavedSource::new(gen, store));
        let mesher = Arc::new(FaceCullMesher);
        let mut streamer = ChunkStreamer::new(src.clone(), reg.clone(), mesher, cfg.clone());
        let mut dwell = DwellTracker::new(if enabled { DEFAULT_DWELL_MS } else { 0 });
        let save = |list: Vec<(ChunkPos, Chunk)>| {
            src.with_store(|s| {
                for (p, c) in &list {
                    s.put(*p, c);
                }
                s.flush().unwrap();
            });
        };
        // 30 分钟代表性游玩：每 3 分钟原地停留（触发 3×3×3 留存）并在期间平移到新区域。
        for segment in 0..10 {
            let eye = BlockPos::new(
                (spawn.x + 32 * segment) as Coord,
                spawn.y as Coord,
                spawn.z as Coord,
            );
            // 等当前窗口加载，并按真实主循环把卸载的留存块交给存档。
            for _ in 0..200 {
                save(streamer.update(eye).evicted);
                if streamer.is_idle() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            // 每段停留 180 秒（3 分钟），共 10 段 = 30 分钟。
            let newly = dwell.advance_loaded("base:overworld", &[eye.chunk()], 180_000, |p| {
                streamer.world().is_loaded(p)
            });
            for p in newly {
                streamer.world_mut().mark_modified(p);
            }
        }
        save(streamer.take_modified());
        let retained = dwell.retained_len();
        drop(streamer);
        let (files, bytes) = dir_stats(dir);
        let total_dir: u64 = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.metadata().ok().map(|m| m.len()))
            .sum();
        let avg = if files > 0 { bytes / files as u64 } else { 0 };
        println!(
            "enabled={enabled} retained_chunks={retained} region_files={files} region_bytes={bytes} avg_region_bytes={avg} total_dir_bytes={total_dir}"
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
