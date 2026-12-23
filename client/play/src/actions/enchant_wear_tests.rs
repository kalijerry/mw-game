//! 阶段 3 返工：`curse_greed` 防刷、超额磨损损毁、免耗保活与被拒清理回归测试。

use crate::actions::{Action, ActionResult, Reject, Tag, ACTIONS_ID};
use crate::game::VoxelGame;
use crate::survival::{Mode, Survival};
use mw_items::enchant::{EnchantData, EnchantEntry};
use mw_items::{ItemStack, PlayerInv};
use mw_world::{BlockPos, BlockRegistry};

fn ench(entries: &[(&str, u8)]) -> EnchantData {
    let mut d = EnchantData {
        version: 1,
        imprints_used: 0,
        entries: entries
            .iter()
            .map(|(id, lv)| EnchantEntry::new(*id, *lv))
            .collect(),
        trailing: Vec::new(),
    };
    d.sort_entries();
    d
}

#[test]
fn curse_greed_anti_farm_and_wear_break_save_and_reject_cleanup() {
    let mut game = VoxelGame::new(29, Default::default()).unwrap();
    let (items, _) = game.shared_catalog();
    let stone = game.registry().lookup("base:stone").unwrap();
    let iron_ore = game.registry().lookup("base:ore_iron").unwrap();
    let pos = BlockPos::new(1, 65, 1);
    let pick_id = items.id("iron_pick").unwrap();
    let max_dur = items.get(pick_id).tool.unwrap().max_durability;

    let greed_pick = items
        .with_enchant(
            ItemStack::new(pick_id, 1),
            Some(&ench(&[("curse_greed", 1)])),
        )
        .unwrap();
    let mut inv = PlayerInv::new();
    inv.inv.set(0, Some(greed_pick));
    inv.selected = 0;
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let mut notices = Vec::new();

    // 1. 玩家放置矿石（last_natural_xp == 0）：greed_bonus 必须为 0。
    game.dim
        .simulation
        .edit(ACTIONS_ID)
        .unwrap()
        .actions
        .ench
        .last_natural_xp
        .insert(pos, 0);
    game.settle_enchant_break(pos, iron_ore, Some(greed_pick), Some(&mut s), &mut notices);
    assert_eq!(game.player_progress().xp, 0);

    // 2. 天然矿石（last_natural_xp == 8）：greed_bonus 发放 250‰ = +2 点。
    game.dim
        .simulation
        .edit(ACTIONS_ID)
        .unwrap()
        .actions
        .ench
        .last_natural_xp
        .insert(pos, 8);
    game.settle_enchant_break(pos, iron_ore, Some(greed_pick), Some(&mut s), &mut notices);
    assert_eq!(game.player_progress().xp, 2);

    // 3. want_wear > 1 耗尽耐久时清空槽位并提示 play.tool.broken（不再静默保活）。
    let almost_broken = items.with_entry(
        greed_pick,
        mw_items::TOOL_WEAR_KEY,
        Some((max_dur - 2).to_le_bytes().to_vec()),
    );
    s.inv.inv.set(0, Some(almost_broken));
    game.dim
        .simulation
        .edit(ACTIONS_ID)
        .unwrap()
        .actions
        .ench
        .last_extra_count = 3;
    notices.clear();
    let handled =
        game.settle_enchant_break(pos, stone, Some(almost_broken), Some(&mut s), &mut notices);
    assert!(handled);
    assert!(s.inv.held().is_none(), "超额磨损耗尽时必须销毁工具");
    assert_eq!(notices.len(), 1);

    // 4. MoltenMagnet 免耗第 6 次可保住被 mw-actions 扣到 None 的最后 1 点耐久。
    let molten = items
        .with_enchant(
            ItemStack::new(pick_id, 1),
            Some(&ench(&[("auto_smelt", 1), ("magnet_pull", 1)])),
        )
        .unwrap();
    let last_pt = items.with_entry(
        molten,
        mw_items::TOOL_WEAR_KEY,
        Some((max_dur - 1).to_le_bytes().to_vec()),
    );
    s.inv.inv.set(0, None);
    game.dim
        .simulation
        .edit(ACTIONS_ID)
        .unwrap()
        .actions
        .ench
        .tool
        .molten_wear_count = 5;
    let saved = game.settle_enchant_break(pos, stone, Some(last_pt), Some(&mut s), &mut notices);
    assert!(saved);
    assert!(s.inv.held().is_some(), "免耗应保住最后 1 点耐久");

    // 5. 主格被拒后 finish_actions 必须清空脏 pending 状态。
    {
        let st = game.dim.simulation.edit(ACTIONS_ID).unwrap();
        st.actions.ench.last_extra_count = 5;
        st.actions.ench.extra_targets.insert(pos);
        st.actions.ench.replace_drops.insert(pos);
    }
    let rej = ActionResult {
        op: 9,
        action: Action::Break {
            pos: [pos.x, pos.y, pos.z],
            face: 0,
        },
        outcome: Err(Reject::OutOfReach),
        handoff: None,
        tag: Tag::Break {
            at: pos,
            block: stone,
            tool: Some(last_pt),
            face: 0,
        },
        changed: Vec::new(),
    };
    game.finish_actions(vec![rej], Some(&mut s), &mut notices);
    let rt = game.enchant_runtime();
    assert_eq!(rt.last_extra_count, 0);
    assert!(rt.extra_targets.is_empty());
    assert!(rt.replace_drops.is_empty());
}
