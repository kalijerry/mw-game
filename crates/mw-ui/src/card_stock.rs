//! 配方卡片判断缺料时认哪些库存。要和 `+` 实际取料的范围一致：
//! 合成格、背包、快捷栏、行囊、副手，加上服务端同步来的附近可用箱子总量；
//! 库网终端则是库网现货加随身物品（不含附近箱子）。

use std::collections::BTreeMap;

use mw_items::fill_plan::{available_counts, ContainerSnap, FillSnapshot};
use mw_items::{ItemId, ItemStack, PlayerInv};

use crate::ui::Screen;
use crate::Data;

/// 配方卡缺料判断用的双份库存：`own` 不含附近箱子，`total` 含附近箱子。
pub(crate) struct CardStock {
    pub(crate) total: BTreeMap<ItemId, u32>,
    pub(crate) own: BTreeMap<ItemId, u32>,
}

/// 汇总当前界面认可的随身/库网库存与服务端同步的附近可用箱子库存。
pub(crate) fn with_nearby(
    screen: &Screen,
    data: &Data,
    player: &PlayerInv,
    nearby: &BTreeMap<ItemId, u32>,
) -> CardStock {
    match screen {
        Screen::Vault(v) => {
            let own: BTreeMap<ItemId, u32> = v
                .joint_counts(player)
                .into_iter()
                .map(|(id, n)| (id, u32::try_from(n).unwrap_or(u32::MAX)))
                .collect();
            CardStock {
                total: own.clone(),
                own,
            }
        }
        _ => {
            let own = available_counts(data.items, &FillSnapshot::from_player(player, &[]));
            let mut total = own.clone();
            for (&id, &count) in nearby {
                if count > 0 {
                    total
                        .entry(id)
                        .and_modify(|n| *n = n.saturating_add(count))
                        .or_insert(count);
                }
            }
            CardStock { total, own }
        }
    }
}

/// 将服务端汇总的附近箱子总量封装为只读虚拟容器快照，供界面填料预览与连锁规划使用。
pub(crate) fn virtual_nearby(nearby: &BTreeMap<ItemId, u32>) -> Vec<ContainerSnap> {
    if nearby.is_empty() {
        return Vec::new();
    }
    let slots = nearby
        .iter()
        .filter(|(_, &count)| count > 0)
        .map(|(&id, &count)| Some(ItemStack::new(id, count)))
        .collect::<Vec<_>>();
    if slots.is_empty() {
        return Vec::new();
    }
    vec![ContainerSnap {
        pos: [0, 0, 0],
        slots,
    }]
}
