//! 按行复用超远景原始样本，过期请求只留下已完成的行。

use super::{sampler_threads, Cell, Coord, Field, CELL, SIZE};

/// 一个世界的原始采样图。按世界行号循环存放，取消后仍可复用已算完的行。
pub struct Sampler {
    pub(super) origins: Vec<Option<[Coord; 2]>>,
    pub(super) cells: Vec<Cell>,
}

impl Sampler {
    /// 按对齐的世界坐标复用交叠格。相同坐标的取样结果必须与窗口位置无关。
    pub fn recenter(
        &mut self,
        origin: [Coord; 2],
        column: impl Fn(Coord, Coord) -> Cell + Sync,
    ) -> Field {
        self.recenter_until(origin, || false, column).unwrap()
    }

    /// 请求过期时停止取样，不交付半张图。换世界或更改取样规则时须重建采样器。
    pub fn recenter_until(
        &mut self,
        origin: [Coord; 2],
        expired: impl Fn() -> bool + Sync,
        column: impl Fn(Coord, Coord) -> Cell + Sync,
    ) -> Option<Field> {
        let step = Coord::from(CELL);
        let start = origin[1].div_euclid(step).rem_euclid(SIZE as Coord) as usize;
        // 轮流分行，沿南北移动时，新露出的窄条也能由所有线程分担。
        let threads = sampler_threads();
        let mut bands: Vec<Vec<_>> = (0..threads).map(|_| Vec::new()).collect();
        let rows = self.cells.chunks_mut(SIZE).zip(&mut self.origins);
        for (i, (row, old)) in rows.enumerate() {
            let j = (i + SIZE - start) % SIZE;
            let at = [origin[0], origin[1] + j as Coord * step];
            if *old != Some(at) {
                bands[i % threads].push((row, old, at));
            }
        }
        let (expired, column) = (&expired, &column);
        let complete = std::thread::scope(|scope| {
            let mut jobs = Vec::new();
            for band in bands.into_iter().filter(|b| !b.is_empty()) {
                jobs.push(scope.spawn(move || {
                    let mut pending = [band[0].0[0]; SIZE];
                    for (row, old, at) in band {
                        if !update_row(row, *old, at, &mut pending, expired, column) {
                            return false;
                        }
                        *old = Some(at);
                    }
                    true
                }));
            }
            jobs.into_iter().all(|job| job.join().unwrap())
        });
        if !complete || expired() {
            return None;
        }
        // 恢复从北到南的顺序。水色邻域在窗口边缘截断，仍须整图重算。
        let (tail, head) = self.cells.split_at(start * SIZE);
        Some(Field::assemble(origin, head.iter().chain(tail).copied()))
    }
}

// 每个线程只暂存一行的新格。补齐之前不覆盖旧行，折返时原数据仍有效。
fn update_row(
    row: &mut [Cell],
    old: Option<[Coord; 2]>,
    at: [Coord; 2],
    pending: &mut [Cell; SIZE],
    expired: &impl Fn() -> bool,
    column: &impl Fn(Coord, Coord) -> Cell,
) -> bool {
    let step = Coord::from(CELL);
    let shift = old
        .filter(|p| p[1] == at[1])
        .and_then(|p| at[0].checked_sub(p[0]))
        .filter(|d| d % step == 0)
        .map_or(SIZE as Coord, |d| d / step);
    let n = shift.unsigned_abs().min(SIZE as u64) as usize;
    if n == 0 {
        return true;
    }
    let first = if shift > 0 { SIZE - n } else { 0 };
    for (i, cell) in pending[..n].iter_mut().enumerate() {
        if i % 32 == 0 && expired() {
            return false;
        }
        let x = at[0] + (first + i) as Coord * step + step / 2;
        *cell = column(x, at[1] + step / 2);
    }
    if shift > 0 {
        row.copy_within(n.., 0);
    } else {
        row.copy_within(..SIZE - n, n);
    }
    row[first..first + n].copy_from_slice(&pending[..n]);
    true
}
