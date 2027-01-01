//! 手持护甲右键穿上：原来那件换到手里。沿用背包的快速移动命令，规则仍在服务端。

use super::RemoteCmd;
use crate::survival::Survival;
use crate::VoxelGame;
use mw_player::{FrameInput, FrameOutput};

impl VoxelGame {
    /// 这次右键没有点开任何东西时，按手持物处理：舀倒液体、召唤卵、抛竿、投掷跃迁珍珠、穿护甲。
    pub(crate) fn pick_remote_held(
        &mut self,
        input: &FrameInput,
        out: &FrameOutput,
        survival: Option<&Survival<'_>>,
    ) {
        self.pick_remote_bucket(input, out, survival);
        self.pick_remote_spawn_egg(input, out, survival);
        self.pick_remote_rod(input, out, survival);
        self.pick_remote_warp_pearl(input, survival);
        self.pick_remote_armor(input, survival);
    }

    /// 本帧右键且手持护甲时发一条快速穿戴。
    pub(crate) fn pick_remote_armor(
        &mut self,
        input: &FrameInput,
        survival: Option<&Survival<'_>>,
    ) {
        let Some(s) = survival.filter(|_| input.use_pressed) else {
            return;
        };
        let held = s.inv.held();
        if held.is_none_or(|h| s.items.get(h.item).armor.is_none()) {
            return;
        }
        let Ok(slot) = u16::try_from(s.inv.selected) else {
            return;
        };
        self.push_remote_use(RemoteCmd::Inv {
            kind: 2,
            slot,
            slot2: 0,
            button: 0,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::remote;
    use super::*;
    use crate::survival::Mode;
    use mw_items::{ItemRegistry, ItemStack, PlayerInv};

    #[test]
    fn right_click_with_armor_asks_to_wear_it_and_other_items_do_not() {
        let mut game = remote();
        let items = ItemRegistry::from_json(
            r#"{"items":[
                {"key":"cap","name":"帽","category":"tool","max_stack":1,
                 "armor":{"slot":"head","defense":1,"toughness":0,
                 "knockback_resistance_permille":0,"max_durability":10}},
                {"key":"stone","name":"石头","category":"block"}
            ]}"#,
        )
        .unwrap();
        let mut inv = PlayerInv::new();
        let cap = items.id("cap").unwrap();
        inv.inv.set(0, Some(ItemStack::new(cap, 1)));
        let click = FrameInput {
            use_pressed: true,
            ..Default::default()
        };
        let s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        game.pick_remote_armor(&FrameInput::default(), Some(&s));
        assert!(game.remote_use_cmds().is_empty(), "没按右键不穿");
        game.pick_remote_armor(&click, Some(&s));
        assert_eq!(
            game.remote_use_cmds(),
            [RemoteCmd::Inv {
                kind: 2,
                slot: 0,
                slot2: 0,
                button: 0
            }]
        );
        let stone = ItemStack::new(items.id("stone").unwrap(), 1);
        s.inv.inv.set(0, Some(stone));
        game.pick_remote_armor(&click, Some(&s));
        assert!(game.remote_use_cmds().is_empty());
    }
}
