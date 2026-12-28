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
    let mut pages = [(plan.runs[0], [0; 4]); MAX_PAGES];
    let pages = &mut pages[..n];
    for (dest, &page) in pages.iter_mut().zip(&plan.runs) {
        let start = page.first_cmd as usize;
        let cmds = &plan.cmds[start..start + page.cmd_count as usize];
        *dest = (page, band_counts(cmds, &distance_sq));
    }
    plan.runs.clear();
    for band in 0..=BOUNDS.len() {
        for (page, counts) in &mut *pages {
            append(&mut plan.runs, *page, counts[band]);
            page.first_cmd += counts[band];
        }
    }
}

/// 每页已经由近到远排列。区间左闭右开，等于界限的命令留给更远一段。
fn band_counts(cmds: &[DrawIndexedIndirectArgs], distance_sq: &impl Fn(u32) -> f32) -> [u32; 4] {
    let n = cmds.len() as u32;
    let (Some(first), Some(last)) = (cmds.first(), cmds.last()) else {
        return [0; 4];
    };
    // 只查首尾之间的界限，等距、长面拆段均不分开。
    let band = |slot| {
        let d = distance_sq(slot);
        BOUNDS
            .iter()
            .position(|&limit| d < limit)
            .unwrap_or(BOUNDS.len())
    };
    let lo = band(first.first_instance);
    if lo == BOUNDS.len() {
        return [0, 0, 0, n];
    }
    let hi = band(last.first_instance);
    let mut ends = [n; 3];
    ends[..lo].fill(0);
    match BOUNDS[lo..hi] {
        [] => {}
        [limit] => {
            ends[lo] = cmds.partition_point(|cmd| distance_sq(cmd.first_instance) < limit) as u32;
        }
        [a, b] => ends[lo..hi].copy_from_slice(&cuts(cmds, distance_sq, [a, b])),
        _ => ends = cuts(cmds, distance_sq, BOUNDS),
    }
    let [a, b, c] = ends;
    [a, b - a, c - b, n - c]
}

/// 页内多个界限共享首次查询，接着交错二分，使同一轮的距离读取互不依赖。
fn cuts<const N: usize>(
    cmds: &[DrawIndexedIndirectArgs],
    distance_sq: &impl Fn(u32) -> f32,
    limits: [f32; N],
) -> [u32; N] {
    let mid = cmds.len() / 2;
    let pivot = distance_sq(cmds[mid].first_instance);
    let mut base = limits.map(|limit| if pivot < limit { mid } else { 0 });
    // 每个 base 处的距离都严格小于对应界限。奇数长度保留较长的一半，不漏掉最后一项。
    let mut len = cmds.len() - mid;
    while len > 1 {
        let half = len / 2;
        for (index, limit) in base.iter_mut().zip(limits) {
            let probe = *index + half;
            if distance_sq(cmds[probe].first_instance) < limit {
                *index = probe;
            }
        }
        len -= half;
    }
    base.map(|i| i as u32 + 1)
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
