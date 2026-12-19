//! 将运行时受控并行原语桥接为电网分页执行器。

use mw_power::{Allocation, Allocator, Grid, LoadReq, PageExecutor};
use mw_runtime::Par;

/// 基于 [`Par`] 的执行器；无线程池时按稳定顺序串行执行。
pub struct ParExecutor<'a>(pub Par<'a>);

impl PageExecutor for ParExecutor<'_> {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        page_size: usize,
        f: F,
    ) {
        assert!(page_size > 0, "page size must be positive");
        let mut chunks: Vec<(usize, &mut [T])> = data
            .chunks_mut(page_size)
            .enumerate()
            .map(|(i, chunk)| (i * page_size, chunk))
            .collect();
        self.0.each(&mut chunks, |(start, chunk)| f(*start, chunk));
    }
}

/// 多连通分量时经 [`ParExecutor`] 并发分配，否则走常规路径。
pub fn dispatch_parallel(
    grid: &Grid,
    allocator: &dyn Allocator,
    loads: &[LoadReq],
    par: Par<'_>,
) -> Allocation {
    if grid.component_count() > 1 && allocator.supports_independent_networks() {
        grid.allocate_parallel(allocator, loads, &ParExecutor(par))
    } else {
        grid.allocate(allocator, loads)
    }
}
