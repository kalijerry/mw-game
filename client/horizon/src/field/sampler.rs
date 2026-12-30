//! 循环复用超远景已打包的样本，过期请求只留下已完成的行。

use super::{sampler_threads, Cell, Coord, Field, PackedCell, CELL, SIZE};

const STEP: Coord = CELL as Coord;

fn ring_start(at: Coord) -> usize {
    at.div_euclid(STEP).rem_euclid(SIZE as Coord) as usize
}

/// 一个世界的采样图。按世界行号和列号循环存放，取消后仍可复用已算完的行。
pub struct Sampler {
    origins: Vec<Option<[Coord; 2]>>,
    cells: Vec<PackedCell>,
}

impl Sampler {
    pub(super) fn new() -> Self {
        Self {
            origins: vec![None; SIZE],
            cells: vec![PackedCell::EMPTY; SIZE * SIZE],
        }
    }

    /// 按对齐的世界坐标复用交叠格。相同坐标的取样结果必须与窗口位置无关。
    pub fn recenter(
        &mut self,
        origin: [Coord; 2],
        column: impl Fn(Coord, Coord) -> Cell + Sync,
    ) -> Field {
        self.recenter_until(origin, || false, column).unwrap()
    }

    /// 请求过期时停止取样和组图，不交付半张图。换世界或更改取样规则时须重建采样器。
    pub fn recenter_until(
        &mut self,
        origin: [Coord; 2],
        expired: impl Fn() -> bool + Sync,
        column: impl Fn(Coord, Coord) -> Cell + Sync,
    ) -> Option<Field> {
        if expired() {
            return None;
        }
        let start = origin.map(ring_start);
        // 轮流分行，沿南北移动时，新露出的窄条也能由所有线程分担。
        let threads = sampler_threads();
        let mut bands: Vec<Vec<_>> = (0..threads).map(|_| Vec::new()).collect();
        let rows = self.cells.chunks_exact_mut(SIZE).zip(&mut self.origins);
        for (i, (row, old)) in rows.enumerate() {
            let j = (i + SIZE - start[1]) % SIZE;
            let at = [origin[0], origin[1] + j as Coord * STEP];
            if *old != Some(at) {
                bands[i % threads].push((row, old, at));
            }
        }
        let update = |band: Vec<Row<'_>>| {
            let mut pending = [PackedCell::EMPTY; SIZE];
            for (row, old, at) in band {
                if !update_row(row, *old, at, &mut pending, &expired, &column) {
                    return false;
                }
                *old = Some(at);
            }
            true
        };
        let mut active = bands.into_iter().filter(|band| !band.is_empty());
        if let Some(first) = active.next() {
            let complete = std::thread::scope(|scope| {
                let workers: Vec<_> = active.map(|band| scope.spawn(|| update(band))).collect();
                let mut complete = update(first);
                for worker in workers {
                    complete &= worker.join().unwrap();
                }
                complete
            });
            if !complete {
                return None;
            }
        }
        // 恢复从北到南、从西到东的顺序。水色邻域仍按当前窗口边缘截断。
        let (tail, head) = self.cells.split_at(start[1] * SIZE);
        let rows = head.chunks_exact(SIZE).chain(tail.chunks_exact(SIZE));
        Field::assemble(origin, rows, start[0], &expired)
    }
}

type Row<'a> = (&'a mut [PackedCell], &'a mut Option<[Coord; 2]>, [Coord; 2]);

// 新格全部取样成功才替换旧格。交叠格留在循环缓冲的原位置。
fn update_row(
    row: &mut [PackedCell],
    old: Option<[Coord; 2]>,
    at: [Coord; 2],
    pending: &mut [PackedCell; SIZE],
    expired: &impl Fn() -> bool,
    column: &impl Fn(Coord, Coord) -> Cell,
) -> bool {
    let shift = old
        .filter(|p| p[1] == at[1])
        .and_then(|p| at[0].checked_sub(p[0]))
        .filter(|d| d % STEP == 0)
        .map_or(SIZE as Coord, |d| d / STEP);
    let n = shift.unsigned_abs().min(SIZE as u64) as usize;
    let first = if shift > 0 { SIZE - n } else { 0 };
    let z = at[1] + STEP / 2;
    for (block, pending) in pending[..n].chunks_mut(32).enumerate() {
        if expired() {
            return false;
        }
        let x = at[0] + (first + block * 32) as Coord * STEP;
        for (i, cell) in pending.iter_mut().enumerate() {
            *cell = PackedCell::new(column(x + i as Coord * STEP + STEP / 2, z));
        }
    }
    let (tail, head) = row.split_at_mut((ring_start(at[0]) + first) % SIZE);
    let split = n.min(head.len());
    head[..split].copy_from_slice(&pending[..split]);
    tail[..n - split].copy_from_slice(&pending[split..n]);
    true
}
