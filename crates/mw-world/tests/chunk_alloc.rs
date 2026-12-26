//! 只计当前线程中区块自身的分配，不计容器、注册表和测试框架。
use mw_world::{BlockId, Chunk, LocalPos, AIR};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::hint::black_box;

thread_local! {
    static CALLS: Cell<usize> = const { Cell::new(0) };
}

struct Count;

#[global_allocator]
static GLOBAL: Count = Count;

// SAFETY: 原样转交指针和布局。计数器为静态初始化、无析构的线程局部值，不会递归分配。
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        CALLS.with(|n| n.set(n.get().wrapping_add(1)));
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

fn measure<T>(op: impl FnOnce() -> T) -> (T, usize) {
    let start = CALLS.with(Cell::get);
    let result = black_box(op());
    (result, CALLS.with(Cell::get) - start)
}

#[test]
fn uniform_storage_is_inline() {
    let bytes = size_of::<Chunk>();
    eprintln!("Chunk {bytes} bytes");
    // 原表示为两张向量、共享下标指针和修订号，混合块不应因此变大。
    assert!(bytes <= size_of::<(Vec<BlockId>, Vec<u32>, usize, u64)>());
    for id in [AIR, BlockId(1)] {
        let (chunk, build) = measure(|| Chunk::filled(id));
        let (mut copy, clone) = measure(|| chunk.clone());
        let p = LocalPos::new(9, 10, 7);
        let (old, unchanged) = measure(|| copy.set(p, id));
        assert_eq!(old, id);
        assert_eq!(copy.revision(), 0);
        let (old, expand) = measure(|| copy.set(p, BlockId(2)));
        assert_eq!(old, id);
        assert_eq!(chunk.get(p), id);
        assert_eq!(copy.set(p, id), BlockId(2));
        let ((), compact) = measure(|| copy.compact());
        let (again, reclone) = measure(|| copy.clone());
        eprintln!(
            "{id:?} build={build} clone={clone} same={unchanged} first={expand} compact={compact} clone_after={reclone}"
        );
        assert_eq!((build, clone, unchanged), (0, 0, 0));
        assert!(expand > 0);
        assert_eq!((compact, reclone), (0, 0));
        assert_eq!(again.uniform(), Some(id));
        assert_eq!(again.revision(), 2);
    }
}
