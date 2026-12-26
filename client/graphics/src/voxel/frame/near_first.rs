//! 主视图按距离分段提交不透明区块，让近处的深度先挡住后方片元。
//! 每个页段仍指向原命令数组，间接参数和剔除索引不动。

use super::batch::{BatchPlan, PageRun};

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
    let mut pages = [plan.runs[0]; MAX_PAGES];
    let pages = &mut pages[..n];
    pages.copy_from_slice(&plan.runs);
    plan.runs.clear();
    for limit in BOUNDS {
        for page in &mut *pages {
            // 同页命令已经由近到远排序，重复实例与拆出的长面段一起移动。
            let start = page.first_cmd as usize;
            let left = &plan.cmds[start..start + page.cmd_count as usize];
            let count = left.partition_point(|cmd| distance_sq(cmd.first_instance) < limit);
            append(&mut plan.runs, *page, count as u32);
            page.first_cmd += count as u32;
            page.cmd_count -= count as u32;
        }
    }
    for &page in pages.iter() {
        append(&mut plan.runs, page, page.cmd_count);
    }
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
