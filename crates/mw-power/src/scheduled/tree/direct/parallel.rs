//! 按森林拆分并行执行 `direct::draw` 的各子树自底向上限流与配对堆构建。

use super::super::compact::Branch;
use super::super::dispatch::Supply;
use super::super::split::Split;
use super::super::NONE;
use super::subwork::SubWork;
use super::{Heap, Sum};
use crate::PageExecutor;

pub(super) use super::subwork::SubWork as WorkBuf;

/// 在拆分出的互不相交子树上并行完成 bottom-up 限流，再在主干上串行收口。
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_bottom_up(
    branches: &[Branch],
    supplies: &[Supply],
    served: &[i64],
    split: &Split,
    works: &mut Vec<SubWork>,
    sums: &mut Vec<Sum>,
    range: &mut Vec<(i64, i64)>,
    first_tops: &mut Vec<u32>,
    first_links: &mut Vec<(u32, u32)>,
    last_tops: &mut Vec<u32>,
    last_links: &mut Vec<(u32, u32)>,
    pool: &impl PageExecutor,
) -> Option<()> {
    let n = branches.len();
    sums.clear();
    sums.resize(n, Sum::default());
    range.clear();
    range.resize(supplies.len(), (0, 0));
    first_tops.clear();
    first_tops.resize(n, NONE);
    last_tops.clear();
    last_tops.resize(n, NONE);
    first_links.clear();
    first_links.resize(supplies.len(), (NONE, NONE));
    last_links.clear();
    last_links.resize(supplies.len(), (NONE, NONE));

    // 复用各子树工作缓冲，稳态下避免反复分配大量小 Vec。
    let count = split.subtrees.len();
    if works.len() < count {
        works.reserve(count - works.len());
        for r in &split.subtrees[works.len()..] {
            works.push(SubWork::new(r.start, r.end));
        }
    }
    for (w, r) in works[..count].iter_mut().zip(&split.subtrees) {
        w.reset(r.start, r.end);
    }
    let mut first = Heap {
        tops: first_tops,
        links: first_links,
        last: false,
    };
    let mut last = Heap {
        tops: last_tops,
        links: last_links,
        last: true,
    };
    for &u in &split.spine {
        sums[u as usize].demand = served[u as usize];
    }
    for (rank, s) in supplies.iter().enumerate() {
        let node = s.node;
        let sub = split.subtrees.partition_point(|r| r.end <= node);
        if let Some(r) = split.subtrees.get(sub) {
            if node >= r.start && node < r.end {
                works[sub]
                    .items
                    .push((rank as u32, (node - r.start) as u32, s.left as i64));
                continue;
            }
        }
        range[rank] = (0, s.left as i64);
        sums[node].most += s.left as i64;
        first.tops[node] = first.join(first.tops[node], rank as u32);
        last.tops[node] = last.join(last.tops[node], rank as u32);
    }
    pool.for_each(&mut works[..count], 1, |_, group| {
        for w in group {
            w.run(branches, served);
        }
    });
    for w in &works[..count] {
        if !w.ok {
            return None;
        }
        sums[w.start] = w.root_sum;
        let map = |li: u32| -> u32 {
            if li == NONE {
                NONE
            } else {
                w.items[li as usize].0
            }
        };
        for (li, &(gr, _, _)) in w.items.iter().enumerate() {
            let gr = gr as usize;
            range[gr] = w.range[li];
            let (fc, fs) = w.first_links[li];
            first.links[gr] = (map(fc), map(fs));
            let (lc, ls) = w.last_links[li];
            last.links[gr] = (map(lc), map(ls));
        }
        first.tops[w.start] = map(w.root_first);
        last.tops[w.start] = map(w.root_last);
    }
    for &u in split.spine.iter().rev() {
        let u = u as usize;
        let b = &branches[u];
        let mut sum = sums[u];
        let mut child = u + 1;
        let end = b.end as usize;
        while child < end {
            let cs = sums[child];
            sum.demand += cs.demand;
            sum.least += cs.least;
            sum.most += cs.most;
            first.rise(child, u);
            last.rise(child, u);
            child = branches[child].end as usize;
        }
        if b.parent != NONE {
            let (low, high) = (sum.demand - b.capacity, sum.demand + b.capacity);
            while sum.least < low {
                let (least, most) = range.get_mut(first.tops[u] as usize)?;
                let more = (low - sum.least).min(*most - *least);
                *least += more;
                sum.least += more;
                if least == most {
                    first.pop(u);
                }
            }
            while sum.most > high {
                let (least, most) = range.get_mut(last.tops[u] as usize)?;
                let less = (sum.most - high).min(*most - *least);
                *most -= less;
                sum.most -= less;
                if least == most {
                    last.pop(u);
                }
            }
        }
        sums[u] = sum;
    }
    Some(())
}

/// 在拆分出的互不相交子树上并行汇总最终支路流量并校验容量上限，复用 `atomics` 缓冲。
pub(super) fn flow_bottom_up(
    branches: &[Branch],
    flow: &mut [i64],
    atomics: &mut Vec<std::sync::atomic::AtomicI64>,
    split: &Split,
    pool: &impl PageExecutor,
) -> Option<()> {
    use std::sync::atomic::{AtomicBool, Ordering};
    let ok = AtomicBool::new(true);
    let n = flow.len();
    if atomics.len() < n {
        atomics.resize_with(n, Default::default);
    }
    pool.for_each(&mut atomics[..n], 2048, |base, chunk| {
        for (off, dst) in chunk.iter_mut().enumerate() {
            *dst.get_mut() = flow[base + off];
        }
    });
    let atomics_ref = &atomics[..n];
    let _ = pool.generate(split.subtrees.len(), 1, |idx| {
        let range = &split.subtrees[idx];
        let mut local_ok = true;
        for at in (range.start + 1..range.end).rev() {
            let b = &branches[at];
            let v = atomics_ref[at].load(Ordering::Relaxed);
            if v.abs() > b.capacity {
                local_ok = false;
                break;
            }
            let p = b.parent as usize;
            let cur = atomics_ref[p].load(Ordering::Relaxed);
            atomics_ref[p].store(cur + v, Ordering::Relaxed);
        }
        let rb = &branches[range.start];
        let rv = atomics_ref[range.start].load(Ordering::Relaxed);
        if (rb.parent == NONE && rv != 0) || (rb.parent != NONE && rv.abs() > rb.capacity) {
            local_ok = false;
        }
        if !local_ok {
            ok.store(false, Ordering::Relaxed);
        }
    });
    if !ok.load(Ordering::Relaxed) {
        return None;
    }
    for &u in split.spine.iter().rev() {
        let u = u as usize;
        let b = &branches[u];
        let mut v = *atomics[u].get_mut();
        let mut child = u + 1;
        let end = b.end as usize;
        while child < end {
            v += *atomics[child].get_mut();
            child = branches[child].end as usize;
        }
        *atomics[u].get_mut() = v;
        if (b.parent == NONE && v != 0) || (b.parent != NONE && v.abs() > b.capacity) {
            return None;
        }
    }
    let atomics_ref = &atomics[..n];
    pool.for_each(flow, 2048, |base, chunk| {
        for (off, dst) in chunk.iter_mut().enumerate() {
            *dst = atomics_ref[base + off].load(Ordering::Relaxed);
        }
    });
    Some(())
}
