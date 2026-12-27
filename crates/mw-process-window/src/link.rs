//! 工艺库的数据线：从工艺库出发沿数据线能走到哪些格。机台挨着这些格才收得到工艺卡。

use std::collections::BTreeSet;

/// 返回接通的全部格子：工艺库本身，以及一格挨一格连到某个工艺库的数据线。
///
/// `near` 给出与一格相邻的格子。没接到任何工艺库的数据线不在结果里。
pub fn connected<C, I>(
    libraries: &BTreeSet<C>,
    lines: &BTreeSet<C>,
    near: impl Fn(C) -> I,
) -> BTreeSet<C>
where
    C: Copy + Ord,
    I: IntoIterator<Item = C>,
{
    let mut out = libraries.clone();
    let mut open: Vec<C> = libraries.iter().copied().collect();
    while let Some(at) = open.pop() {
        for next in near(at) {
            if lines.contains(&next) && out.insert(next) {
                open.push(next);
            }
        }
    }
    out
}
