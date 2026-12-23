//! 阶段 3 `mw-actions` 回归测试：采掘铭刻公式、防重复刷历练、`soul_anchor` 死亡留身与 `ench.v1` 无损保留。

mod enchantkit;

use mw_actions::enchant::{
    greed_xp_bonus, is_silk_target, is_vein_target, mining_xp, ore_fortune_bonus, smelt_output,
    tool_wear_for_break, XpTracker,
};
use mw_enchant::{summarize_tool, EnchantData, EnchantEntry};
use mw_items::{ItemStack, Kind, Recipe, RecipeRegistry};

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
fn artisan_beat_molten_magnet_and_unbreaking_wear() {
    let artisan = ench(&[("area_work", 2), ("quick_hand", 1)]);
    let m = summarize_tool(&artisan);
    // 范围施工 9 格在工匠节拍共鸣下统一仅计 2 点基础磨损
    assert_eq!(tool_wear_for_break(&m, Some(&artisan), 9, 42, 0, false), 2);
    // 单格仍为 1 点
    assert_eq!(tool_wear_for_break(&m, Some(&artisan), 1, 42, 0, false), 1);

    let molten = ench(&[("auto_smelt", 1), ("magnet_pull", 1)]);
    let mm = summarize_tool(&molten);
    assert_eq!(tool_wear_for_break(&mm, Some(&molten), 1, 42, 0, false), 1);
    assert_eq!(tool_wear_for_break(&mm, Some(&molten), 1, 42, 0, true), 0);

    // 确定性 unbreaking：同种子与磨损永远给出一致结果
    let unb = ench(&[("unbreaking", 3)]);
    let um = summarize_tool(&unb);
    let skipped = (0..100u32)
        .filter(|&w| tool_wear_for_break(&um, Some(&unb), 1, 12345, w, false) == 0)
        .count();
    assert!(skipped > 25 && skipped < 75, "unexpected skipped={skipped}");
    let skipped_again = (0..100u32)
        .filter(|&w| tool_wear_for_break(&um, Some(&unb), 1, 12345, w, false) == 0)
        .count();
    assert_eq!(skipped, skipped_again);
}

#[test]
fn vein_silk_fortune_greed_and_xp_anti_farm() {
    assert!(is_vein_target("base:ore_iron"));
    assert!(is_vein_target("base:log_oak"));
    assert!(!is_vein_target("base:stone"));
    assert!(is_silk_target("base:ore_iron"));
    assert!(is_silk_target("base:ice"));
    assert!(is_silk_target("base:glass"));
    assert!(!is_silk_target("base:dirt"));

    let greed = ench(&[("fortune_ore", 2), ("curse_greed", 1)]);
    let gm = summarize_tool(&greed);
    assert_eq!(greed_xp_bonus(8, &gm), 10);
    let a = ore_fortune_bonus(99, [1, 2, 3], "base:ore_iron", Some(&greed));
    let b = ore_fortune_bonus(99, [1, 2, 3], "base:ore_iron", Some(&greed));
    assert_eq!(a, b);
    assert_eq!(
        ore_fortune_bonus(99, [1, 2, 3], "base:stone", Some(&greed)),
        0
    );

    // 防重复刷历练：玩家放置的矿石挖掉返 0，天然矿石按 hardness/10 返点
    let mut tracker = XpTracker::default();
    let pos = [4, 20, 4];
    tracker.mark_placed(pos, "base:ore_iron");
    assert_eq!(tracker.settle_break(pos, 3_000, "base:ore_iron"), 0);
    assert_eq!(tracker.settle_break(pos, 3_000, "base:ore_iron"), 3);
    assert_eq!(mining_xp(3_000, "base:ore_iron", true), 0);
}

#[test]
fn smelt_output_uses_furnace_recipes() {
    let (reg, _, _) = enchantkit::rig(0);
    let mut recipes = RecipeRegistry::default();
    let ore = reg.id("quartz").unwrap();
    let out = reg.id("coal").unwrap();
    recipes
        .add(Recipe {
            id: "test_smelt".into(),
            station: "furnace".into(),
            kind: Kind::Process {
                inputs: vec![ItemStack::new(ore, 1)],
                time_ms: 1000,
                energy: 0,
            },
            output: ItemStack::new(out, 1),
        })
        .unwrap();
    assert_eq!(
        smelt_output(&recipes, &reg, "base:quartz").as_deref(),
        Some("coal")
    );
    assert_eq!(smelt_output(&recipes, &reg, "base:fiber"), None);
}

#[test]
fn soul_anchor_stays_in_inventory_on_death_unless_unstable_suspended() {
    let (reg, _, _) = enchantkit::rig(0);
    let pick_id = reg.id("iron_pick").unwrap();
    let bound = reg
        .with_enchant(
            ItemStack::new(pick_id, 1),
            Some(&ench(&[("soul_anchor", 1)])),
        )
        .unwrap();
    assert!(mw_items::enchant_stats::is_soul_anchored(
        &reg, bound, false
    ));

    let unstable_bound = reg
        .with_enchant(
            ItemStack::new(pick_id, 1),
            Some(&ench(&[("soul_anchor", 1), ("curse_unstable", 1)])),
        )
        .unwrap();
    // 满耐久生效；低耐久（<200‰）暂停
    assert!(mw_items::enchant_stats::is_soul_anchored(
        &reg,
        unstable_bound,
        false
    ));
    let (_, max) = reg.tool_durability(unstable_bound).unwrap();
    let worn = reg.damage_tool(unstable_bound, max - 1).unwrap();
    assert!(!mw_items::enchant_stats::is_soul_anchored(
        &reg, worn, false
    ));
}
