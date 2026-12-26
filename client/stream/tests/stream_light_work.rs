//! 固定种子的小片浮石和开阔天空，比较原提示扫描与依赖唤醒。MW_LIGHT_ROUTE=1 使用 32×6 视距。

use mw_stream::{ChunkStreamer, StreamConfig};
use mw_world::{
    BlockDef, BlockId, Chunk, ChunkPos, ChunkSource, FaceCullMesher, LightRows, LocalPos, Registry,
    CHUNK_VOLUME,
};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

const SEED: u64 = 4623;

struct Sky(Option<mpsc::Sender<ChunkPos>>);

impl ChunkSource for Sky {
    fn generate(&self, p: ChunkPos) -> Chunk {
        let key = (p.x as u64).wrapping_mul(73) ^ (p.z as u64).wrapping_mul(269) ^ SEED;
        let mut chunk = Chunk::default();
        if p.y == 2 && key % 79 == 0 {
            chunk.set(LocalPos::new(8, 0, 8), BlockId(1));
        }
        chunk
    }

    fn try_generate(&self, p: ChunkPos) -> Option<Chunk> {
        if let Some(requests) = &self.0 {
            requests.send(p).unwrap();
            None
        } else {
            Some(self.generate(p))
        }
    }

    fn deferred(&self) -> bool {
        self.0.is_some()
    }
}

fn rss_kib() -> Option<usize> {
    std::fs::read_to_string("/proc/self/status")
        .ok()?
        .lines()
        .find_map(|line| line.strip_prefix("VmRSS:"))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

fn run(hosted: bool, wakeups: bool, large: bool) -> Vec<(ChunkPos, LightRows)> {
    let cfg = StreamConfig {
        radius_h: if large { 32 } else { 5 },
        radius_v: 6,
        max_generating: 128,
        max_inserts: 128,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let (requests, rx) = mpsc::channel();
    let source = Arc::new(Sky(hosted.then_some(requests)));
    let mut s = ChunkStreamer::new(source.clone(), Arc::new(reg), Arc::new(FaceCullMesher), cfg);
    if wakeups {
        s.set_light_wakeups(true);
    }
    let mut pending = Vec::new();
    let start = Instant::now();
    let mut rss_peak = None;
    let mut at = ChunkPos::new(0, 0, 0);
    for frame in 0.. {
        if frame == 4 || frame == 12 {
            at = at.offset([1, 0, 0]);
        }
        if frame == 20 {
            s.set_facing([-1., 0.]);
            at = at.offset([-1, 0, 0]);
        }
        if hosted {
            // 请求当帧返回空，隔一帧再由宿主回送，走权威快照的安装入口。
            for p in pending.drain(..) {
                if !s.is_chunk_loaded(p) {
                    s.insert_remote(p, source.generate(p));
                }
            }
            pending.extend(rx.try_iter());
        }
        s.update(at.origin());
        if frame % 16 == 0 {
            rss_peak = rss_peak.max(rss_kib());
        }
        if frame >= 20 && pending.is_empty() && s.is_idle() {
            s.update(at.origin());
            if s.is_idle() {
                break;
            }
        }
        assert!(
            start.elapsed() < Duration::from_secs(150),
            "{:?}",
            s.stats()
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    let elapsed = start.elapsed();
    let dispatch = s.timings().light;
    let mut waits = s.wait_samples().1.to_vec();
    waits.sort_unstable();
    let p95 = waits[waits.len() * 95 / 100];
    let work = s.light_work();
    eprintln!(
        "seed={SEED} hosted={hosted} wakeups={wakeups} {work:?} mesh_p95_us={p95} loaded={} light_dispatch={dispatch:?} elapsed={elapsed:?} rss_peak_kib={:?}",
        s.stats().loaded,
        rss_peak.max(rss_kib())
    );
    assert_eq!(work.parked, 0);
    assert!(work.peak <= 8192);
    if !wakeups {
        assert_eq!(work.peak, 0);
    }
    // 以目标视野为准，保留圈可能因各线程到达顺序而不同。
    let open = LightRows::new(&[0xf0; CHUNK_VOLUME]);
    s.target_chunks(at.origin())
        .into_iter()
        .filter_map(|p| {
            assert!(s.world().light_settled(p), "漏掉 {p:?}");
            let light = s.world().light_chunk(p).unwrap();
            // 满天光是已知值，其他区块保留全部格子逐一比较。
            (light != &open).then(|| (p, light.clone()))
        })
        .collect()
}

#[test]
fn both_sources_match_the_hint_only_baseline() {
    let large = std::env::var_os("MW_LIGHT_ROUTE").is_some();
    for hosted in [false, true] {
        let old = run(hosted, false, large);
        let new = run(hosted, true, large);
        assert_eq!(old.len(), new.len());
        for (a, b) in old.into_iter().zip(new) {
            assert_eq!(a, b);
        }
    }
}
