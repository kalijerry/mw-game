//! 验证 `column_envelope` 在 `v1` 列上与 `top_of_column` 一致且零堆分配。

use mw_world::Registry;
use mw_worldgen::envelope::column_envelope;
use mw_worldgen::stages::top_of_column;
use mw_worldgen::{Palette, WorldGen};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

struct CountingAlloc;

static ALLOC_COUNT: AtomicUsize = AtomicUsize::new(0);

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[test]
fn column_envelope_has_zero_heap_allocations_and_matches_v1() {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    let gen = WorldGen::standard(42, palette);
    let ctx = gen.ctx();

    let samples = [(0, 0), (17, -33), (900, -1300), (-2048, 711)];
    for &(x, z) in &samples {
        let expected = top_of_column(&ctx, x, z);
        let before = ALLOC_COUNT.load(Ordering::SeqCst);
        let env = column_envelope(&ctx, x, z);
        let after = ALLOC_COUNT.load(Ordering::SeqCst);
        assert_eq!(after - before, 0, "column_envelope allocated at ({x}, {z})");
        assert_eq!(env.base_top, expected);
    }
}
