//! 投运时间和双回成环。

use crate::{Line, Pos, SITE};

/// 放线和试送电：每格线路半秒游戏时间。
pub fn commission_ms(length: u64) -> u64 {
    length.saturating_mul(500)
}

fn near(a: Pos, b: Pos) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= SITE as u64)
}

/// `line` 在 `others` 里有没有另一回：两端各在同一座站里，间隔和塔都不共用。
pub fn ringed<'a>(line: &Line, others: impl IntoIterator<Item = &'a Line>) -> bool {
    let [a, b] = line.bays;
    others.into_iter().any(|other| {
        let [c, d] = other.bays;
        let apart = ![c, d].contains(&a) && ![c, d].contains(&b);
        let same = (near(a, c) && near(b, d)) || (near(a, d) && near(b, c));
        apart && same && other.towers.iter().all(|t| !line.towers.contains(t))
    })
}
