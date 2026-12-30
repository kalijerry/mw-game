//! 主视图按距离分段提交不透明区块，让近处的深度先挡住后方片元。
//! 每个页段仍指向原命令数组，间接参数和剔除索引不动。

use super::batch::{BatchPlan, DrawIndexedIndirectArgs, PageRun};

#[cfg(test)]
mod plan_tests;
#[cfg(test)]
mod tests;

/// 限制切页次数。常规远视距只占几页，页很多时沿用原计划。
const MAX_PAGES: usize = 8;
/// 以区块中心计，近处约每翻倍再切一段，更远处整段提交。
const BOUNDS: [f32; 3] = [48. * 48., 112. * 112., 240. * 240.];

pub(super) fn near_first(plan: &mut BatchPlan, distance_sq: impl Fn(u32) -> f32) {
    let n = plan.runs.len();
    if !(2..=MAX_PAGES).contains(&n) {
        return;
    }
    let mut page_bands = [None; MAX_PAGES];
    let (mut prev_hi, mut prev_page) = (0usize, None);
    let mut needs_reorder = false;
    // 页内已按距离排列。页间顺序只取决于首尾段，不必先找页内切点。
    for (&page, bands) in plan.runs.iter().zip(&mut page_bands) {
        *bands = band_range(page_commands(&plan.cmds, page), &distance_sq);
        if let Some((lo, hi)) = *bands {
            needs_reorder |= lo < prev_hi || prev_page == Some(page.page);
            prev_hi = hi;
            prev_page = Some(page.page);
        } else {
            needs_reorder = true;
        }
    }
    if !needs_reorder {
        return;
    }

    let mut pages = [(plan.runs[0], [0; 4]); MAX_PAGES];
    let pages = &mut pages[..n];
    let mut active = 0u8;
    let mut nonempty_segments = 0;
    for ((dest, &page), &bands) in pages.iter_mut().zip(&plan.runs).zip(&page_bands) {
        let counts = bands.map_or([0; 4], |(lo, hi)| {
            band_counts_between(page_commands(&plan.cmds, page), &distance_sq, lo, hi)
        });
        *dest = (page, counts);
        for (band, &count) in counts.iter().enumerate() {
            if count > 0 {
                active |= 1 << band;
                nonempty_segments += 1;
            }
        }
    }
    plan.runs.clear();
    // 合并只会减少页段数，现有容量可能不足时才精确计数。
    if plan.runs.capacity() < nonempty_segments {
        plan.runs.reserve(merged_run_count(pages, active));
    }
    for band in 0..=BOUNDS.len() {
        if active & (1 << band) == 0 {
            continue;
        }
        for (page, counts) in &mut *pages {
            let count = counts[band];
            if count != 0 {
                append(&mut plan.runs, *page, count);
                page.first_cmd += count;
            }
        }
    }
}

fn merged_run_count(pages: &[(PageRun, [u32; 4])], active: u8) -> usize {
    let mut last_page = None;
    let mut merged = 0usize;
    for band in 0..=BOUNDS.len() {
        if active & (1 << band) == 0 {
            continue;
        }
        for (page, counts) in pages {
            if counts[band] != 0 && last_page != Some(page.page) {
                merged += 1;
                last_page = Some(page.page);
            }
        }
    }
    merged
}

fn page_commands(cmds: &[DrawIndexedIndirectArgs], page: PageRun) -> &[DrawIndexedIndirectArgs] {
    let start = page.first_cmd as usize;
    &cmds[start..start + page.cmd_count as usize]
}

fn band_range(
    cmds: &[DrawIndexedIndirectArgs],
    distance_sq: &impl Fn(u32) -> f32,
) -> Option<(usize, usize)> {
    let (first, last) = (cmds.first()?, cmds.last()?);
    let band_of = |d: f32| {
        BOUNDS
            .iter()
            .position(|&limit| d < limit)
            .unwrap_or(BOUNDS.len())
    };
    // 只查首尾之间的界限，等距、长面拆段均不分开。
    let first_slot = first.first_instance;
    let lo = band_of(distance_sq(first_slot));
    if lo == BOUNDS.len() || first_slot == last.first_instance {
        return Some((lo, lo));
    }
    Some((lo, band_of(distance_sq(last.first_instance))))
}

#[cfg(test)]
fn band_counts(cmds: &[DrawIndexedIndirectArgs], distance_sq: &impl Fn(u32) -> f32) -> [u32; 4] {
    band_range(cmds, distance_sq).map_or([0; 4], |(lo, hi)| {
        band_counts_between(cmds, distance_sq, lo, hi)
    })
}

/// 每页已经由近到远排列。区间左闭右开，等于界限的命令留给更远一段。
fn band_counts_between(
    cmds: &[DrawIndexedIndirectArgs],
    distance_sq: &impl Fn(u32) -> f32,
    lo: usize,
    hi: usize,
) -> [u32; 4] {
    let n = cmds.len() as u32;
    if lo == hi {
        let mut counts = [0; 4];
        counts[lo] = n;
        return counts;
    }
    let mut ends = [n; 3];
    ends[..lo].fill(0);
    match BOUNDS[lo..hi] {
        [] => unreachable!(),
        [limit] => {
            ends[lo] = 1 + cmds[1..cmds.len() - 1]
                .partition_point(|cmd| distance_sq(cmd.first_instance) < limit)
                as u32;
        }
        [a, b] => ends[lo..hi].copy_from_slice(&cuts2(cmds, distance_sq, [a, b])),
        _ => ends = cuts3(cmds, distance_sq, BOUNDS),
    }
    let [a, b, c] = ends;
    [a, b - a, c - b, n - c]
}

enum Narrow {
    Split {
        lo: usize,
        hi: usize,
        mid: usize,
        pivot: f32,
    },
    At(u32),
}

/// 当所有界限仍在 pivot 同侧时先单次二分收窄区间，避免每轮重复探测同一中点。
#[inline]
fn narrow<const N: usize>(
    cmds: &[DrawIndexedIndirectArgs],
    distance_sq: &impl Fn(u32) -> f32,
    limits: [f32; N],
) -> Narrow {
    let (mut lo, mut hi) = (0usize, cmds.len() - 1);
    loop {
        if hi - lo <= 1 {
            return Narrow::At(hi as u32);
        }
        let mid = lo + (hi - lo) / 2;
        let pivot = distance_sq(cmds[mid].first_instance);
        if pivot < limits[0] {
            lo = mid;
        } else if pivot >= limits[N - 1] || pivot.is_nan() {
            hi = mid;
        } else {
            return Narrow::Split { lo, hi, mid, pivot };
        }
    }
}

/// 双界限交错二分；仅用下标比较复用 mid，不引入数据依赖分支以保持并发访存。
fn cuts2(
    cmds: &[DrawIndexedIndirectArgs],
    distance_sq: &impl Fn(u32) -> f32,
    limits: [f32; 2],
) -> [u32; 2] {
    let (lo, hi, mid, pivot) = match narrow(cmds, distance_sq, limits) {
        Narrow::Split { lo, hi, mid, pivot } => (lo, hi, mid, pivot),
        Narrow::At(at) => return [at; 2],
    };
    let (mut i0, mut i1, mut len) = (lo, mid, hi - mid);
    while len > 1 {
        let half = len / 2;
        let (p0, p1) = (i0 + half, i1 + half);
        let d0 = if p0 == mid {
            pivot
        } else {
            distance_sq(cmds[p0].first_instance)
        };
        let d1 = distance_sq(cmds[p1].first_instance);
        if d0 < limits[0] {
            i0 = p0;
        }
        if d1 < limits[1] {
            i1 = p1;
        }
        len -= half;
    }
    [i0 as u32 + 1, i1 as u32 + 1]
}

/// 三界限交错二分；仅按下标复用同轮重复探测点与 mid，保留独立距离读取。
fn cuts3(
    cmds: &[DrawIndexedIndirectArgs],
    distance_sq: &impl Fn(u32) -> f32,
    limits: [f32; 3],
) -> [u32; 3] {
    let (lo, hi, mid, pivot) = match narrow(cmds, distance_sq, limits) {
        Narrow::Split { lo, hi, mid, pivot } => (lo, hi, mid, pivot),
        Narrow::At(at) => return [at; 3],
    };
    let (mut i0, mut i1, mut i2) = (lo, if pivot < limits[1] { mid } else { lo }, mid);
    let mut len = hi - mid;
    while len > 1 {
        let half = len / 2;
        let (p0, p1, p2) = (i0 + half, i1 + half, i2 + half);
        let d0 = if p0 == mid {
            pivot
        } else {
            distance_sq(cmds[p0].first_instance)
        };
        let d2 = distance_sq(cmds[p2].first_instance);
        let d1 = if p1 == p0 {
            d0
        } else if p1 == p2 {
            d2
        } else if p1 == mid {
            pivot
        } else {
            distance_sq(cmds[p1].first_instance)
        };
        if d0 < limits[0] {
            i0 = p0;
        }
        if d1 < limits[1] {
            i1 = p1;
        }
        if d2 < limits[2] {
            i2 = p2;
        }
        len -= half;
    }
    [i0 as u32 + 1, i1 as u32 + 1, i2 as u32 + 1]
}

fn append(runs: &mut Vec<PageRun>, page: PageRun, count: u32) {
    if count == 0 {
        return;
    }
    // 前一段的末页可能就是下一段的首页，这时不用多发一次调用。
    if let Some(last) = runs.last_mut().filter(|r| r.page == page.page) {
        debug_assert_eq!(last.first_cmd + last.cmd_count, page.first_cmd);
        last.cmd_count += count;
    } else {
        runs.push(PageRun {
            cmd_count: count,
            ..page
        });
    }
}
