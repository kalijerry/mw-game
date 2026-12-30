//! 轨道升降塔的单工位时序与气态轨道位抽吸表。

use crate::{names, wrr::Weighted, Part};
use serde::Deserialize;

/// 矿团类型定义（对应区域表中的 `clumps` 条目）。
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ClumpType {
    /// 矿团类型名（如 `A`、`B`、`C`、`D`）。
    pub name: String,
    /// 适用的作业距离闭区间 `(最小, 最大)`。
    pub range: (u32, u32),
    /// 在适用范围内的抽选权重。
    pub weight: u32,
    /// 成分名与权重列表。
    pub comp: Vec<Part>,
}

/// 轨道升降塔单趟往返作业记录。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trip {
    /// 命中的矿团类型下标。
    pub kind: usize,
    /// 本趟出发时间（毫秒）。
    pub start_ms: u64,
    /// 本趟完成时间（毫秒）。
    pub end_ms: u64,
    /// 本趟带回的矿块数。
    pub blocks: u32,
}

/// 给定作业距离 `d` 的单趟往返耗时（毫秒），公式为 `(2 * d + 20) * 1000`。
pub fn trip_ms(d: u32) -> u64 {
    (2 * u64::from(d) + 20) * 1000
}

/// 计算 `trips` 趟累计消耗的钻头量（单位千分之一枚，每趟 125）。
pub fn drill_bits_milli(trips: u64) -> u64 {
    trips.saturating_mul(125)
}

fn sequence(types: &[ClumpType], d: u32) -> Weighted {
    Weighted::new(
        types
            .iter()
            .map(|t| {
                if (1..=100).contains(&d) && (t.range.0..=t.range.1).contains(&d) {
                    t.weight
                } else {
                    0
                }
            })
            .collect(),
    )
}

/// 按完成时间截断。变更只在下一次出发前生效，无候选则等到下一次变更。
pub fn schedule(types: &[ClumpType], d0: u32, changes: &[(u64, u32)], until_ms: u64) -> Vec<Trip> {
    let mut changes = changes.to_vec();
    changes.sort_by_key(|c| c.0);
    let mut changes = changes.into_iter().peekable();
    let mut d = d0;
    let mut w = sequence(types, d);
    let mut trips = vec![];
    let mut now = 0;
    while now < until_ms {
        while let Some((_, next)) = changes.next_if(|c| c.0 <= now) {
            if d != next {
                d = next;
                w = sequence(types, d);
            }
        }
        let Some(kind) = w.next() else {
            let Some((at, _)) = changes.peek() else {
                break;
            };
            now = *at;
            continue;
        };
        let Some(end_ms) = now.checked_add(trip_ms(d)).filter(|t| *t <= until_ms) else {
            break;
        };
        trips.push(Trip {
            kind,
            start_ms: now,
            end_ms,
            blocks: 64,
        });
        now = end_ms;
    }
    trips
}

/// 气态轨道位限定在深外域和浮礁带，每个深度返回流体名和每周期份数。
pub fn siphon(region: &str, depth: u8) -> Option<(&'static str, u32)> {
    if !matches!(region, "deep" | "reef") {
        return None;
    }
    let slot = usize::from(depth.checked_sub(1)?);
    let fluid = *[names::GAS, names::NEAR, names::FAR, names::DEEP].get(slot)?;
    Some((fluid, 400 << slot))
}
