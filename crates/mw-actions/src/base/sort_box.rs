//! 箱子窗口的整理。种类 8：按背包整理同一套规则重排整只箱子，物品总数不变；
//! 熔炉和抽屉柜不收。玩家一侧没有变化。

use crate::base::keys::res_key;
use crate::base::player_ops::player_part;
use crate::base::{BasePlans, BaseViews};
use crate::Part;
use mw_items::sort::sort_range;
use mw_items::{Inventory, ItemStack};
use mw_mod_containers::{ContainersDomain, Intent as BoxIntent};
use mw_runtime::action::{Domain, Reject};
use mw_world::Coord;

/// 种类编号。
pub(crate) const SORT: u8 = 8;

pub(crate) fn check_boxes(
    views: &BaseViews<'_>,
    player: u64,
    pos: [Coord; 3],
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let reg = views.player.registry();
    views.player.core(player).ok_or(Reject::Missing)?;
    let chest = views.containers.chest(pos).ok_or(Reject::Missing)?;
    let cells = chest.keyed();
    let mut inv = Inventory::new(cells.len());
    for (i, cell) in cells.iter().enumerate() {
        let Some((key, count)) = cell else { continue };
        let item = reg.id(&key.item).ok_or(Reject::Invalid("物品未登记"))?;
        let stack = ItemStack {
            item,
            count: *count,
            data: reg.intern_data(key.data.iter().cloned().collect()),
        };
        inv.set(i, Some(stack));
    }
    let len = inv.len();
    sort_range(reg, &mut inv, 0..len, &[]);
    let to: Vec<_> = (0..len)
        .map(|i| inv.get(i).map(|s| (res_key(reg, s), s.count)))
        .collect();
    if to == cells {
        return Err(Reject::Invalid("已经整理好了"));
    }
    let intent = BoxIntent::Arrange {
        pos,
        to,
        expect: None,
    };
    let checked = ContainersDomain::check(views.containers, &intent)?;
    plans.containers = Some(checked.plan.clone());
    Ok(Part::of::<ContainersDomain>(&checked))
}

pub(crate) fn check_transfer(
    views: &BaseViews<'_>,
    player: u64,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    player_part(views, player, Vec::new(), plans)
}
