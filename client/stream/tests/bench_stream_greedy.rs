//! 1/2/4 线程 `GreedyMesher` 流式加载吞吐与分配计数基准，手动运行：
//! `cargo test --release --manifest-path client/Cargo.toml -p mw-stream --test bench_stream_greedy -- --ignored --nocapture`

use mw_stream::{ChunkStreamer, StreamConfig};
use mw_world::{BlockPos, GreedyMesher, Registry};
use mw_worldgen::{Palette, WorldGen};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

struct CountingAlloc;

static COUNTING: AtomicBool = AtomicBool::new(false);
static ALLOC_CALLS: AtomicUsize = AtomicUsize::new(0);
static ALLOC_BYTES: AtomicUsize = AtomicUsize::new(0);

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if COUNTING.load(Ordering::Relaxed) {
            ALLOC_CALLS.fetch_add(1, Ordering::Relaxed);
            ALLOC_BYTES.fetch_add(layout.size(), Ordering::Relaxed);
        }
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if COUNTING.load(Ordering::Relaxed) {
            ALLOC_CALLS.fetch_add(1, Ordering::Relaxed);
            ALLOC_BYTES.fetch_add(new_size, Ordering::Relaxed);
        }
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

const START: BlockPos = BlockPos::new(8, 70, 8);
const SEED: i64 = 1076;
const RH: i32 = 6;
const RV: i32 = 3;

fn run_case(threads: usize) -> (f64, u64, u64, u64, usize, usize) {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    let cfg = StreamConfig {
        radius_h: RH,
        radius_v: RV,
        threads,
        max_inserts: 24,
        max_generating: threads * 4,
        max_snapshots: 24,
        ..StreamConfig::default()
    };
    let mut s = ChunkStreamer::new(
        Arc::new(WorldGen::standard(SEED, palette)),
        Arc::new(reg),
        Arc::new(GreedyMesher),
        cfg,
    );
    ALLOC_CALLS.store(0, Ordering::Relaxed);
    ALLOC_BYTES.store(0, Ordering::Relaxed);
    COUNTING.store(true, Ordering::Relaxed);
    let t0 = Instant::now();
    let mut frames = 0u32;
    loop {
        let _ = s.update(START);
        frames += 1;
        if s.is_idle() {
            let _ = s.update(START);
            frames += 1;
            if s.is_idle() {
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let settle_ms = t0.elapsed().as_secs_f64() * 1000.0;
    COUNTING.store(false, Ordering::Relaxed);
    let st = s.timings();
    let loaded = s.stats().loaded.max(1);
    let allocs = ALLOC_CALLS.load(Ordering::Relaxed) / loaded;
    let bytes = ALLOC_BYTES.load(Ordering::Relaxed) / loaded;
    eprintln!(
        "BENCH_STREAM_GREEDY threads={threads} frames={frames} settle_ms={settle_ms:.2} \
w_gen={}ms/{}j w_light={}ms/{}j w_mesh={}ms/{}j \
meshes_ms={:.2} allocs_per_loaded={allocs} bytes_per_loaded={bytes}",
        st.worker_ms[0],
        st.worker_jobs[0],
        st.worker_ms[1],
        st.worker_jobs[1],
        st.worker_ms[2],
        st.worker_jobs[2],
        st.meshes.as_secs_f64() * 1000.0,
    );
    (
        settle_ms,
        st.worker_ms[0],
        st.worker_ms[1],
        st.worker_ms[2],
        allocs,
        bytes,
    )
}

#[test]
#[ignore]
fn bench_stream_greedy_pipeline() {
    let mut base_ms = 0.0;
    for threads in [1, 2, 4] {
        let (ms, ..) = run_case(threads);
        if threads == 1 {
            base_ms = ms;
        }
        eprintln!(
            "BENCH_STREAM_GREEDY_SPEEDUP threads={threads} speedup={:.2}x",
            base_ms / ms
        );
    }
}
