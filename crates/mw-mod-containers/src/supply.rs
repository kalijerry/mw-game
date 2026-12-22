//! 工程单位在工程仓里存取：挖出的放进去，填方用的取出来，结果写成一份暂存差量。

use crate::hopper::{room, Port};
use crate::{Containers, ContainersStage, Write};
use mw_items::ItemStack;

/// 往 `pos` 处的普通容器放进 `add`（物品键与件数），再取走 `take` 一件的差量。
///
/// 只碰没有附加数据的物品。没有容器、放不下或没有可取的时返回 `None`，不会只做一半。
pub fn supply_stage(
    state: &Containers,
    pos: [i32; 3],
    add: &[(String, u32)],
    take: Option<&str>,
) -> Option<ContainersStage> {
    let chest = state.get(pos)?;
    let items = state.items();
    let mut slots = chest.slots().to_vec();
    for (key, count) in add {
        let stack = ItemStack::new(items.id(key)?, 1);
        for _ in 0..*count {
            let j = room(&slots, Port::Store, false, &stack, items)?;
            slots[j] = Some(stack.with_count(slots[j].map_or(0, |s| s.count) + 1));
        }
    }
    if let Some(key) = take {
        let id = items.id(key)?;
        let plain = |s: &Option<ItemStack>| s.is_some_and(|s| s.item == id && s.data.is_none());
        let j = slots.iter().rposition(plain)?;
        let stack = slots[j]?;
        slots[j] = (stack.count > 1).then(|| stack.with_count(stack.count - 1));
    }
    let image = slots
        .iter()
        .map(|s| s.map(|s| (chest.key_of(&s), s.count)))
        .collect();
    let mut stage = ContainersStage::default();
    stage.put(pos, Write::Image(image));
    Some(stage)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{commit, Chest};
    use std::sync::Arc;

    const AT: [i32; 3] = [1, 2, 3];

    fn depot(slots: usize) -> Containers {
        let items = Arc::new(
            mw_items::ItemRegistry::from_json(
                r#"{"items":[{"key":"cobble","name":"圆石","category":"block"}]}"#,
            )
            .unwrap(),
        );
        let mut all = Containers::new(items.clone());
        all.insert(AT, Chest::from_slots(vec![None; slots], items));
        all
    }

    fn total(all: &Containers) -> u32 {
        let slots = all.get(AT).unwrap().slots();
        slots.iter().flatten().map(|s| s.count).sum()
    }

    #[test]
    fn spoil_goes_in_and_material_comes_out() {
        let mut all = depot(1);
        let key = "cobble".to_owned();
        let one = [(key.clone(), 1)];
        assert!(supply_stage(&all, AT, &[], Some(&key)).is_none(), "空仓");
        for _ in 0..64 {
            let stage = supply_stage(&all, AT, &one, None).unwrap();
            commit(&mut all, stage, 0);
        }
        assert_eq!(total(&all), 64);
        assert!(supply_stage(&all, AT, &one, None).is_none(), "满仓");
        let stage = supply_stage(&all, AT, &[], Some(&key)).unwrap();
        commit(&mut all, stage, 0);
        assert_eq!(total(&all), 63);
        assert!(supply_stage(&all, [0; 3], &one, None).is_none(), "没有仓");
    }
}
