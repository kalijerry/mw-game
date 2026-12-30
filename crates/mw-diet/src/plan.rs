//! 厨房备料计划生成、原子校验扣料与按序执行。

use crate::{Kitchen, Pos};
use std::collections::{BTreeMap, BTreeSet};

/// 一次制作所需的物品、工序与水量。
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Need {
    /// 所需物品标识与数量列表。
    pub items: Vec<(String, u32)>,
    /// 所需工序列表。
    pub processes: Vec<String>,
    /// 所需水量（微单位）。
    pub water_micro: u32,
}
/// 备料检查发现的缺口。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Short {
    /// 缺少指定物品及数量。
    Item {
        /// 缺少的物品标识。
        id: String,
        /// 缺少的数量。
        missing: u32,
    },
    /// 缺少指定工序。
    Process(String),
    /// 缺少指定水量（微单位）。
    Water {
        /// 缺少的水量（微单位）。
        missing_micro: u32,
    },
}
/// 备料扣除来源。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Src {
    /// 从厨房指定橱柜的指定格位扣除。
    Cabinet {
        /// 橱柜格坐标。
        pos: Pos,
        /// 格位索引。
        slot: usize,
    },
    /// 从玩家背包扣除。
    Player,
}
/// 经规划后可执行的一次扣料方案。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// 逐项扣料记录 `(来源, 物品标识, 数量)`。
    pub takes: Vec<(Src, String, u32)>,
    /// 需要扣除的水量（微单位）。
    pub water_micro: u32,
}
/// 菜谱按当前备料充足度划分的分组。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    /// 备料齐全，可直接制作。
    Can,
    /// 仅缺一项条件。
    OneShort,
    /// 缺两项及以上条件。
    Cannot,
}
/// 将备料规划结果归入 [`Group`]。
pub fn classify(r: &Result<Plan, Vec<Short>>) -> Group {
    match r {
        Ok(_) => Group::Can,
        Err(v) if v.len() == 1 => Group::OneShort,
        _ => Group::Cannot,
    }
}

/// 生成备料扣料计划：优先按 `(距离, 坐标)` 从未预留橱柜取料，不足部分从玩家背包补足，同时校验工序与水量。
pub fn plan(k: &Kitchen, player: &BTreeMap<String, u32>, need: &Need) -> Result<Plan, Vec<Short>> {
    let mut wanted = BTreeMap::<&str, u64>::new();
    for (id, n) in &need.items {
        *wanted.entry(id).or_default() += u64::from(*n);
    }
    let mut takes = Vec::new();
    let mut cabinets = k
        .cabinets
        .iter()
        .filter(|c| !c.reserved)
        .collect::<Vec<_>>();
    cabinets.sort_by_key(|c| (c.dist, c.pos));
    for c in cabinets {
        for (slot, entry) in c.slots.iter().enumerate() {
            let Some((id, have)) = entry else { continue };
            let Some(remaining) = wanted.get_mut(id.as_str()) else {
                continue;
            };
            let n = (*remaining).min(u64::from(*have));
            if n > 0 {
                takes.push((Src::Cabinet { pos: c.pos, slot }, id.clone(), n as u32));
                *remaining -= n;
            }
        }
    }
    let mut short = Vec::new();
    for (id, n) in wanted {
        let taken = n.min(u64::from(player.get(id).copied().unwrap_or(0)));
        if taken > 0 {
            takes.push((Src::Player, id.to_owned(), taken as u32));
        }
        if taken < n {
            short.push(Short::Item {
                id: id.to_owned(),
                missing: (n - taken).min(u64::from(u32::MAX)) as u32,
            });
        }
    }
    let mut seen = BTreeSet::new();
    for id in &need.processes {
        if !k.processes.contains(id) && seen.insert(id) {
            short.push(Short::Process(id.clone()));
        }
    }
    if need.water_micro > k.water_micro {
        short.push(Short::Water {
            missing_micro: need.water_micro - k.water_micro,
        });
    }
    if !short.is_empty() {
        return Err(short);
    }
    Ok(Plan {
        takes,
        water_micro: need.water_micro,
    })
}

/// Validate the selected slots and total each deduction before committing.
/// A stale plan cannot leave a half-paid meal.
pub fn try_apply(k: &mut Kitchen, player: &mut BTreeMap<String, u32>, p: &Plan) -> bool {
    if p.water_micro > k.water_micro {
        return false;
    }
    let mut bins = BTreeMap::<(usize, usize), u32>::new();
    let mut bag = BTreeMap::<&str, u32>::new();
    for (src, id, n) in &p.takes {
        let (amount, have) = match *src {
            Src::Cabinet { pos, slot } => {
                let Some(i) = k.cabinets.iter().position(|c| c.pos == pos && !c.reserved) else {
                    return false;
                };
                let Some(Some((key, have))) = k.cabinets[i].slots.get(slot) else {
                    return false;
                };
                if key != id {
                    return false;
                }
                (bins.entry((i, slot)).or_default(), *have)
            }
            Src::Player => (
                bag.entry(id).or_default(),
                player.get(id).copied().unwrap_or(0),
            ),
        };
        if *n > have - *amount {
            return false;
        }
        *amount += n;
    }
    for ((i, slot), n) in bins {
        let entry = &mut k.cabinets[i].slots[slot];
        let count = &mut entry.as_mut().unwrap().1;
        *count -= n;
        if *count == 0 {
            *entry = None;
        }
    }
    for (id, n) in bag {
        if let Some(have) = player.get_mut(id) {
            *have -= n;
            if *have == 0 {
                player.remove(id);
            }
        }
    }
    k.water_micro -= p.water_micro;
    true
}

/// 按计划扣料，但不告诉调用方结果：计划过期或无效时什么都不扣，悄悄忽略。
/// 需要知道成没成就用 [`try_apply`]。
pub fn apply(k: &mut Kitchen, player: &mut BTreeMap<String, u32>, p: &Plan) {
    try_apply(k, player, p);
}

/// 依次为多名玩家生成备料计划并原子扣料，返回每条命令的结果。
pub fn run_in_order(
    k: &mut Kitchen,
    players: &mut [BTreeMap<String, u32>],
    cmds: &[(usize, Need)],
) -> Vec<Result<Plan, Vec<Short>>> {
    cmds.iter()
        .map(|(who, need)| {
            let p = players.get_mut(*who).ok_or_else(Vec::new)?;
            let chosen = plan(k, p, need)?;
            if !try_apply(k, p, &chosen) {
                return Err(Vec::new());
            }
            Ok(chosen)
        })
        .collect()
}
