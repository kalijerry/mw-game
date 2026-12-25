//! `Tree::grants` 的并行预检前缀与并行子树汇总。

use super::super::compact::{Branch, MAX_TOTAL};
use super::super::split::Split;
use super::super::{Tree, NONE};
use super::ports::StampedPorts;
use crate::{LoadReq, LoadResult, PageExecutor, Power, TermStatus, Wait};
use std::ops::Range;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::Mutex;

const PAR_LOADS: usize = 4096;
const PAR_CHUNK: usize = 1024;
const INIT_CHUNK: usize = 2048;
const EPOCH_STEP: u64 = 1u64 << 32;
const EPOCH_MASK: u64 = (u32::MAX as u64) << 32;
const MULTI_BIT: u64 = 1u64 << 31;
const IDX_MASK: u64 = (1u64 << 31) - 1;

/// 并行检查 `0..sure` 前缀时用于标记同节点多笔申请的版本化认领表。
#[derive(Default)]
pub(super) struct Claims {
    epoch: u64,
    slots: Vec<AtomicU64>,
}

impl Claims {
    fn reset(&mut self, n: usize) {
        self.epoch = self.epoch.wrapping_add(EPOCH_STEP);
        if self.slots.len() < n {
            self.slots.resize_with(n, Default::default);
        }
        if self.epoch == 0 {
            for slot in &mut self.slots {
                *slot.get_mut() = 0;
            }
            self.epoch = EPOCH_STEP;
        }
    }

    /// 跨过 `sure` 边界时把单笔前缀节点补记进端口表，保证后续重复端口扣减一致。
    pub(super) fn seed_port(
        &mut self,
        node: usize,
        ports: &mut StampedPorts,
        loads: &[LoadReq],
        results: &[LoadResult],
    ) {
        let slot = self.slots[node].get_mut();
        if (*slot & EPOCH_MASK) != self.epoch || (*slot & MULTI_BIT) != 0 {
            return;
        }
        let prev = (*slot & IDX_MASK) as usize;
        *slot = 0;
        let load = &loads[prev];
        let left = ports.left(node, load.port);
        if results[prev].wait == Wait::None {
            *left -= load.demand;
        }
    }
}

pub(super) fn init_buffers(
    spare: &mut Vec<AtomicI64>,
    served: &mut Vec<AtomicI64>,
    supply: &[i64],
    pool: &impl PageExecutor,
) {
    let n = supply.len();
    if spare.len() < n {
        spare.resize_with(n, Default::default);
    }
    if served.len() < n {
        served.resize_with(n, Default::default);
    }
    if n >= 8192 {
        let served_ref = &served[..n];
        // 两次初始化合并为单次屏障，减少每拍线程同步次数。
        pool.for_each(&mut spare[..n], INIT_CHUNK, |base, chunk| {
            for (off, dst) in chunk.iter_mut().enumerate() {
                *dst.get_mut() = supply[base + off];
                served_ref[base + off].store(0, Ordering::Relaxed);
            }
        });
    } else {
        for (dst, &src) in spare[..n].iter_mut().zip(supply) {
            *dst.get_mut() = src;
        }
        for dst in &mut served[..n] {
            *dst.get_mut() = 0;
        }
    }
}

/// 当 `sure >= PAR_LOADS` 时并行生成并处理 `loads[..sure]`；无碰撞时每节点仅一次 CAS。
/// 所有 `Ok` 同节点多笔申请在收尾阶段按原序重放；单笔超 `MAX_TOTAL` 时返回 `None`。
#[allow(clippy::too_many_arguments)]
pub(super) fn prefix_parallel(
    tree: &Tree,
    topo: &crate::Topology,
    loads: &[LoadReq],
    supply: &[i64],
    sure: usize,
    spare: &mut [AtomicI64],
    served: &mut [AtomicI64],
    ports: &mut StampedPorts,
    claims: &mut Claims,
    pool: &impl PageExecutor,
) -> Option<(Vec<LoadResult>, Power)> {
    if !(PAR_LOADS..(1usize << 31)).contains(&sure) {
        return None;
    }
    claims.reset(supply.len());
    let epoch = claims.epoch;
    let multi_tag = epoch | MULTI_BIT;
    let claim_slots = &claims.slots;
    let spare_ref = &*spare;
    let served_ref = &*served;
    let overflow = AtomicBool::new(false);
    let multi_buf: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());
    let mut results = pool.generate(sure, PAR_CHUNK, |i| {
        let load = &loads[i];
        let status = topo.load_status(load);
        if status != TermStatus::Ok {
            return LoadResult {
                id: load.id,
                granted: 0,
                wait: Wait::Status(status),
            };
        }
        if load.demand > MAX_TOTAL {
            overflow.store(true, Ordering::Relaxed);
        }
        let node = tree.place(load.port.node);
        let tag = epoch | (i as u64);
        let slot = &claim_slots[node];
        let mut cur = slot.load(Ordering::Relaxed);
        loop {
            if (cur & EPOCH_MASK) != epoch {
                match slot.compare_exchange_weak(cur, tag, Ordering::Relaxed, Ordering::Relaxed) {
                    Ok(_) => {
                        let wait = if load.demand > load.port.capacity() {
                            Wait::PortLimit
                        } else {
                            if load.demand > 0 && load.demand <= MAX_TOTAL {
                                let d = load.demand as i64;
                                // 唯一认领者在屏障前独占该节点的 spare/served 槽位。
                                let sp = spare_ref[node].load(Ordering::Relaxed);
                                spare_ref[node].store(sp - d, Ordering::Relaxed);
                                served_ref[node].store(d, Ordering::Relaxed);
                            }
                            Wait::None
                        };
                        return LoadResult {
                            id: load.id,
                            granted: if wait == Wait::None { load.demand } else { 0 },
                            wait,
                        };
                    }
                    Err(actual) => cur = actual,
                }
            } else if cur == multi_tag {
                multi_buf.lock().unwrap().push((node, i));
                return LoadResult {
                    id: load.id,
                    granted: 0,
                    wait: Wait::None,
                };
            } else {
                let prev = (cur & IDX_MASK) as usize;
                match slot.compare_exchange_weak(
                    cur,
                    multi_tag,
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                ) {
                    Ok(_) => {
                        let mut m = multi_buf.lock().unwrap();
                        m.push((node, prev));
                        m.push((node, i));
                        return LoadResult {
                            id: load.id,
                            granted: 0,
                            wait: Wait::None,
                        };
                    }
                    Err(actual) => cur = actual,
                }
            }
        }
    });
    if overflow.load(Ordering::Relaxed) {
        return None;
    }
    let mut multi = multi_buf.into_inner().unwrap();
    if !multi.is_empty() {
        multi.sort_unstable_by_key(|&(node, idx)| (node, idx));
        multi.dedup();
        let mut prev_node = usize::MAX;
        for &(node, idx) in &multi {
            if node != prev_node {
                *spare[node].get_mut() = supply[node];
                *served[node].get_mut() = 0;
                prev_node = node;
            }
            let load = &loads[idx];
            let left = ports.left(node, load.port);
            let wait = if load.demand > *left {
                Wait::PortLimit
            } else {
                if load.demand > 0 {
                    *left -= load.demand;
                    *spare[node].get_mut() -= load.demand as i64;
                    *served[node].get_mut() += load.demand as i64;
                }
                Wait::None
            };
            results[idx] = LoadResult {
                id: load.id,
                granted: if wait == Wait::None { load.demand } else { 0 },
                wait,
            };
        }
    }
    let mut held: Power = 0;
    for s in served.iter_mut() {
        let v = *s.get_mut();
        if v > 0 {
            held = held.checked_add(v as Power).filter(|&h| h <= MAX_TOTAL)?;
        }
    }
    Some((results, held))
}

/// 按森林拆分并行执行自底向上汇总，结果与单线程 `gather` 逐节点完全一致。
pub(super) fn gather_parallel(
    branches: &[Branch],
    spare: &mut [AtomicI64],
    split: &Split,
    tasks: &mut Vec<Range<usize>>,
    pool: &impl PageExecutor,
) -> bool {
    let enough = AtomicBool::new(true);
    let spare_ref = &*spare;
    tasks.clear();
    tasks.extend_from_slice(&split.subtrees);
    pool.for_each(tasks, 1, |_, group| {
        let mut ok = true;
        for range in group {
            let (root, end) = (range.start, range.end);
            for at in (root + 1..end).rev() {
                let b = &branches[at];
                let s = spare_ref[at].load(Ordering::Relaxed);
                ok &= s >= -b.capacity;
                if b.parent != NONE {
                    let parent = b.parent as usize;
                    let add = s.min(b.capacity);
                    let cur = spare_ref[parent].load(Ordering::Relaxed);
                    spare_ref[parent].store(cur + add, Ordering::Relaxed);
                }
            }
            let b = &branches[root];
            ok &= spare_ref[root].load(Ordering::Relaxed) >= -b.capacity;
        }
        if !ok {
            enough.store(false, Ordering::Relaxed);
        }
    });
    let mut ok = enough.load(Ordering::Relaxed);
    for &u in split.spine.iter().rev() {
        let u = u as usize;
        let b = &branches[u];
        let mut sum = *spare[u].get_mut();
        let mut child = u + 1;
        let end = b.end as usize;
        while child < end {
            let cb = &branches[child];
            sum += (*spare[child].get_mut()).min(cb.capacity);
            child = cb.end as usize;
        }
        *spare[u].get_mut() = sum;
        ok &= sum >= -b.capacity;
    }
    ok
}
