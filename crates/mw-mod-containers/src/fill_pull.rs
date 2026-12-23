//! 原子配方填料的容器侧辅助：权限核对、确定性快照与跨多容器的原子取料核验。

use crate::{ContainersDomain, ContainersRead, ContainersStage, Dir, Intent, Plan};
use mw_items::fill_plan::{sort_container_coords, ContainerSnap, FillPull, FillSource};
use mw_runtime::action::{Domain, Ledger, Pin, Reject, ResKey};
use mw_runtime::Coord;
use std::collections::{BTreeMap, BTreeSet};

/// 单次原子配方填料最多检查的候选邻近容器数。
pub const MAX_FILL_CONTAINERS: usize = 8;

/// 多容器取料核验产出：各容器转移计划、去重修订锁、负向守恒账与合并后的入料清单。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PullBundle {
    /// 按序应用于 `ContainersStage` 的转移计划列表。
    pub plans: Vec<Plan>,
    /// 被触及容器的修订锁，去重升序。
    pub pins: Vec<Pin>,
    /// 容器侧的负向守恒账（`Place::Container(pos), -n`）。
    pub ledger: Ledger,
    /// 按 `ResKey` 聚合的调出物品总量，交给玩家域对冲。
    pub incoming: Vec<(ResKey, u32)>,
}

/// 核对候选容器锁权限并按距离升序 + 坐标字典序生成只读槽位快照。
///
/// 候选列表中若出现他人已上锁的容器或数量超限，整笔拒绝。
/// 熔炉与换算抽屉不参与配方自动取料。
pub fn snapshot_containers(
    view: &dyn ContainersRead,
    origin: [Coord; 3],
    coords: &[[Coord; 3]],
    player: u64,
) -> Result<Vec<ContainerSnap>, Reject> {
    if coords.len() > MAX_FILL_CONTAINERS {
        return Err(Reject::Invalid("候选容器过多"));
    }
    let mut ordered = coords.to_vec();
    sort_container_coords(origin, &mut ordered);
    let mut out = Vec::with_capacity(ordered.len());
    for pos in ordered {
        if view.access(pos).is_some_and(|a| !a.allows(player)) {
            return Err(Reject::Invalid("容器已上锁"));
        }
        let Some(chest) = view.chest(pos) else {
            continue;
        };
        if chest.is_furnace() || chest.converting() {
            continue;
        }
        out.push(ContainerSnap {
            pos,
            slots: chest.slots().to_vec(),
        });
    }
    Ok(out)
}

/// 将 `FillPlan::pulls` 中指向容器的条目核对为可原子提交的容器域计划与守恒账。
pub fn check_pulls(
    view: &(dyn ContainersRead + 'static),
    pulls: &[FillPull],
) -> Result<PullBundle, Reject> {
    let mut scratch = ContainersStage::default();
    let mut plans = Vec::new();
    let mut pin_set = BTreeSet::new();
    let mut ledger = Ledger::default();
    let mut totals: BTreeMap<ResKey, u32> = BTreeMap::new();
    for pull in pulls {
        let FillSource::Container(pos) = pull.source else {
            continue;
        };
        let chest = view.chest(pos).ok_or(Reject::Missing)?;
        let key = chest.key_of(&pull.stack);
        let slot = u32::try_from(pull.slot).map_err(|_| Reject::Invalid("槽位越界"))?;
        let intent = Intent::Transfer {
            pos,
            slot,
            count: pull.stack.count,
            dir: Dir::ToPlayer,
            key: key.clone(),
            expect: None,
        };
        let checked = ContainersDomain::check(view, &intent)?;
        ContainersDomain::apply(view, &mut scratch, &checked.plan)?;
        pin_set.extend(checked.writes);
        ledger.append(checked.ledger);
        plans.push(checked.plan);
        let entry = totals.entry(key).or_insert(0);
        *entry = entry
            .checked_add(pull.stack.count)
            .ok_or(Reject::Invalid("容器取料件数溢出"))?;
    }
    Ok(PullBundle {
        plans,
        pins: pin_set.into_iter().collect(),
        ledger,
        incoming: totals.into_iter().collect(),
    })
}
