//! 单独的测试进程统计堆分配，隔离同一进程内其他测试的噪声。
use mw_world::{ChunkPos, Coord, Registry};
use mw_worldgen::{landscape, Palette, WorldGen};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

#[global_allocator]
static MEMORY: Counter = Counter;
struct Counter;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static BIGGEST: AtomicUsize = AtomicUsize::new(0);

// SAFETY: 原样转发系统分配器的参数和指针，只在成功分配后做无分配的原子计数。
unsafe impl GlobalAlloc for Counter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: 布局直接来自调用方。
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            BIGGEST.fetch_max(layout.size(), Relaxed);
            let previous = LIVE.fetch_add(layout.size(), Relaxed);
            PEAK.fetch_max(previous + layout.size(), Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        // SAFETY: 这对指针和布局来自同一系统分配器。
        unsafe { System.dealloc(ptr, layout) };
    }
}

fn snapshot() -> usize {
    LIVE.load(Relaxed)
}

#[test]
fn title_is_lazy_and_a_roaming_world_has_a_bounded_working_set() {
    let mut registry = Registry::new();
    let palette = Palette::register(&mut registry)
        .unwrap()
        .with_loose_layers(&mut registry)
        .unwrap();
    let start = snapshot();
    PEAK.store(start, Relaxed);
    BIGGEST.store(0, Relaxed);
    let definition = landscape::builtin();
    let world = WorldGen::mountains(42, palette, &definition).unwrap();
    let map = world.height.mountains().unwrap().atlas();
    for i in -40..40 {
        std::hint::black_box(map.overview(i * 8192, 0));
    }
    assert_eq!(map.cached_regions(), 0);
    assert!(
        BIGGEST.load(Relaxed) < 128 * 1024,
        "建档选择或概览提前分配了大陆格网"
    );
    assert!(PEAK.load(Relaxed).saturating_sub(start) < 1024 * 1024);

    let travel = |step: Coord| {
        let x = step * 16384;
        let z = step * -8192;
        let c = map.column(x, z);
        let pos = ChunkPos::new(x / 16, c.bed.div_euclid(16), z / 16);
        std::hint::black_box(world.chunk(pos));
        assert!(map.cached_regions() <= 16);
    };
    for i in 0..24 {
        travel(i);
    }
    assert_eq!(map.cached_regions(), 16);
    let warm = snapshot();
    for i in 24..48 {
        travel(i);
    }
    let later = snapshot();
    let peak = PEAK.load(Relaxed);
    eprintln!("堆字节 预热 {warm} 远行 {later} 峰值 {peak}");
    assert!(
        later.saturating_sub(warm) < 8 * 1024 * 1024,
        "淘汰后仍保留整批大陆"
    );
    assert!(peak < 1 << 30, "世界生成堆分配超过 1 GiB");
}
