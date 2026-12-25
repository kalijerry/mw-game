//! 把森林拆成互不相交的子树区间和一条较短的主干，供并行的自底向上汇总复用。

use super::compact::Branch;
use std::ops::Range;

/// 限制主干节点上限，避免极端深链把拆分本身变慢。
const MAX_SPINE: usize = 4096;

/// 森林的并行拆分结果：`subtrees` 彼此无重叠，`spine` 按先序升序排列。
pub(super) struct Split {
    pub(super) subtrees: Vec<Range<usize>>,
    pub(super) spine: Vec<u32>,
}

impl Split {
    /// 生成拆分；若可用子树不足两片则返回 `None`，调用方直接走串行路径。
    pub(super) fn build(branches: &[Branch], roots: &[u32], min_size: usize) -> Option<Self> {
        let mut subtrees = Vec::new();
        let mut spine = Vec::new();
        let mut stack: Vec<u32> = roots.iter().copied().rev().collect();
        while let Some(u) = stack.pop() {
            let start = u as usize;
            let end = branches[start].end as usize;
            let size = end - start;
            if size < min_size || spine.len() >= MAX_SPINE {
                subtrees.push(start..end);
                continue;
            }
            let mut child = start + 1;
            if child >= end {
                subtrees.push(start..end);
                continue;
            }
            spine.push(u);
            let mark = stack.len();
            while child < end {
                stack.push(child as u32);
                child = branches[child].end as usize;
            }
            // 反转刚压入的子节点，弹出时保持先序升序，使 `spine` 逆序必为自底向上。
            stack[mark..].reverse();
        }
        (subtrees.len() >= 2).then_some(Self { subtrees, spine })
    }
}
