//! 联机工具损坏提示：只在最后一点耐久、生存模式时出现。

use super::tests::remote;
use crate::survival::{Mode, Survival};
use mw_items::{ItemStack, PlayerInv};

#[test]
fn only_the_last_point_of_durability_warns() {
    let game = remote();
    let (items, _) = crate::default_items().unwrap();
    let pick = items.id("wooden_pick").unwrap();
    let max = items.get(pick).tool.unwrap().max_durability;
    let fresh = ItemStack::new(pick, 1);
    let worn = items.damage_tool(fresh, max - 1).unwrap();
    for (stack, mode, count) in [
        (fresh, Mode::Survival, 0),
        (worn, Mode::Survival, 1),
        (worn, Mode::Creative, 0),
    ] {
        let mut inv = PlayerInv::new();
        inv.inv.set(0, Some(stack));
        let s = Survival {
            inv: &mut inv,
            items: &items,
            mode,
        };
        let mut notices = Vec::new();
        game.warn_remote_wear(Some(&s), &mut notices);
        assert_eq!(notices.len(), count);
    }
}
