//! 折叠树的剩余供电汇总与带跳数预算的增量试批。

use super::super::compact::Branch;
use super::super::NONE;
use crate::Power;

pub(super) struct Surplus<'a> {
    pub(super) branches: &'a [Branch],
    /// 每片子树在不计上游电缆时还能往外送多少，负数是需要送进来的量。
    /// 汇总之前只计本节点。
    pub(super) spare: &'a mut Vec<i64>,
    /// 本次试批沿途减去的量，供不上时原样加回。
    pub(super) trail: &'a mut Vec<(u32, i64)>,
}

impl Surplus<'_> {
    /// 从叶到根汇总一遍，返回目前记下的申请能否全部供上。
    pub(super) fn gather(&mut self) -> bool {
        let mut enough = true;
        for at in (0..self.branches.len()).rev() {
            let b = &self.branches[at];
            let spare = self.spare[at];
            // 根的上游没有电缆，容量记为零。
            enough &= spare >= -b.capacity;
            if b.parent != NONE {
                self.spare[b.parent as usize] += spare.min(b.capacity);
            }
        }
        enough
    }

    /// 汇总之后再批一份。若跳数超出 `budget`，原样回滚并返回 `None` 以便切换 [`Headroom`](super::super::chains::Headroom)。
    pub(super) fn grant_within(
        &mut self,
        node: usize,
        demand: Power,
        budget: &mut usize,
    ) -> Option<bool> {
        self.trail.clear();
        let (mut at, mut less) = (node, demand as i64);
        loop {
            if *budget == 0 {
                for &(at, less) in self.trail.iter() {
                    self.spare[at as usize] += less;
                }
                return None;
            }
            *budget -= 1;
            let b = &self.branches[at];
            let before = self.spare[at];
            let after = before - less;
            self.spare[at] = after;
            self.trail.push((at as u32, less));
            if after < -b.capacity {
                for &(at, less) in self.trail.iter() {
                    self.spare[at as usize] += less;
                }
                return Some(false);
            }
            less = before.min(b.capacity) - after.min(b.capacity);
            if less == 0 || b.parent == NONE {
                return Some(true);
            }
            at = b.parent as usize;
        }
    }
}
