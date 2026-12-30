//! 物品悬停提示的内容与富文本提示卡入口：支持护甲、食物/营养分组、耐久、模组与铭刻词条分层。
//!
//! 开关是整个界面共用的一个全局设置，由外壳每帧按设置写入 [`set_advanced`]，
//! 各个界面不必逐层传参。

use mw_items::{Category, ItemId, ItemRegistry, ItemStack};
use std::sync::atomic::{AtomicBool, Ordering};

pub use crate::tips_build::draw_item_tooltip;
pub use crate::tips_card::{draw_rich_tooltip, RichTipRow, RichTooltip};

static ADVANCED: AtomicBool = AtomicBool::new(false);

/// 打开或关闭物品高级提示。
pub fn set_advanced(on: bool) {
    ADVANCED.store(on, Ordering::Relaxed);
}

/// 高级提示现在是否开着。
pub fn advanced() -> bool {
    ADVANCED.load(Ordering::Relaxed)
}

pub(crate) fn category_text(c: Category) -> String {
    let key = match c {
        Category::Tool => "ui.tips.cat.tool",
        Category::Device => "ui.tips.cat.device",
        Category::Block => "ui.tips.cat.block",
        Category::Material => "ui.tips.cat.material",
        Category::Other => "ui.tips.cat.other",
        Category::SpawnEgg => "ui.tips.cat.spawn_egg",
    };
    crate::i18n::tr(key)
}

pub(crate) fn food_group_text(group: &str) -> String {
    let key = match group {
        "grain" => "ui.tips.food_group.grain",
        "produce" => "ui.tips.food_group.produce",
        "meat_egg" => "ui.tips.food_group.meat_egg",
        "dairy" => "ui.tips.food_group.dairy",
        "plant_protein" => "ui.tips.food_group.plant_protein",
        _ => return group.to_owned(),
    };
    crate::i18n::tr(key)
}

pub(crate) fn format_permille_pct(permille: u16) -> String {
    if permille % 10 == 0 {
        format!("{}", permille / 10)
    } else {
        format!("{}.{}", permille / 10, permille % 10)
    }
}

/// 将词条等级格式化为罗马数字（1..=5）。
pub(crate) fn roman_level(level: u8) -> &'static str {
    match level {
        1 => "I",
        2 => "II",
        3 => "III",
        4 => "IV",
        5 => "V",
        _ => "",
    }
}

/// 一个物品的提示行：名字、标准名；护甲/食物再附属性；高级提示开着时再有类别、堆叠上限。
pub fn item_lines(reg: &ItemRegistry, item: ItemId) -> Vec<String> {
    let def = reg.get(item);
    let mut lines = vec![
        crate::i18n::item_def_name(def),
        mw_core::names::standard_name(&def.key),
    ];
    if let Some(weapon) = def.weapon {
        lines.push(crate::i18n::tr_args(
            "ui.tips.weapon_damage",
            &[("damage", &weapon.base_damage.to_string())],
        ));
        lines.push(crate::i18n::tr_args(
            "ui.tips.weapon_cooldown",
            &[("ms", &weapon.attack_cooldown_ms.to_string())],
        ));
        if weapon.sweep {
            lines.push(crate::i18n::tr("ui.tips.weapon_sweep"));
        }
        if weapon.shield_break {
            lines.push(crate::i18n::tr("ui.tips.weapon_shield_break"));
        }
    }
    if let Some(armor) = def.armor.filter(|a| a.defense > 0) {
        lines.push(crate::i18n::tr_args(
            "ui.tips.armor_defense",
            &[("defense", &armor.defense.to_string())],
        ));
        if armor.toughness > 0 {
            lines.push(crate::i18n::tr_args(
                "ui.tips.armor_toughness",
                &[("toughness", &armor.toughness.to_string())],
            ));
        }
        if armor.knockback_resistance_permille > 0 {
            let pct = format_permille_pct(armor.knockback_resistance_permille);
            lines.push(crate::i18n::tr_args(
                "ui.tips.armor_knockback",
                &[("pct", &pct)],
            ));
        }
    }
    if let Some(food) = &def.food {
        let sat = format!("{:.1}", food.effective_saturation_milli() as f32 / 1000.0);
        lines.push(crate::i18n::tr_args(
            "ui.tips.food_stats",
            &[("satiety", &food.satiety.to_string()), ("sat", &sat)],
        ));
        if !food.groups.is_empty() {
            let joined = food
                .groups
                .iter()
                .map(|g| food_group_text(g))
                .collect::<Vec<_>>()
                .join(" / ");
            lines.push(crate::i18n::tr_args(
                "ui.tips.food_groups",
                &[("groups", &joined)],
            ));
        }
    }
    if advanced() {
        let cat = category_text(def.category);
        lines.push(crate::i18n::tr_args(
            "ui.tips.category",
            &[("category", &cat)],
        ));
        lines.push(crate::i18n::tr_args(
            "ui.tips.max_stack",
            &[("count", &def.max_stack.to_string())],
        ));
    }
    lines
}

/// 配方界面里的提示行：名字下面再标一行来源。
pub(crate) fn sourced_lines(reg: &ItemRegistry, item: ItemId) -> Vec<String> {
    let mut lines = item_lines(reg, item);
    lines.push(crate::i18n::tr("ui.tips.source"));
    lines
}

/// 一堆物品的提示行：在 [`item_lines`] 基础上，为工具和护甲追加当前与最大耐久、工作模组及铭刻词条。
pub fn stack_lines(reg: &ItemRegistry, stack: ItemStack) -> Vec<String> {
    let mut lines = item_lines(reg, stack.item);
    if let Some((cur, max)) = reg
        .tool_durability(stack)
        .or_else(|| reg.armor_durability(stack))
    {
        lines.push(crate::i18n::tr_args(
            "ui.tips.durability",
            &[("cur", &cur.to_string()), ("max", &max.to_string())],
        ));
    }
    let parts = reg
        .modular_armor(stack)
        .map(|w| w.parts())
        .unwrap_or_default();
    if reg
        .modular_armor(stack)
        .is_some_and(|w| w.guard().is_none())
    {
        lines.push(crate::i18n::tr("ui.tips.armor_assemble"));
    } else if let Some(spec) = reg.armor_spec(stack).filter(|_| !parts.is_empty()) {
        lines.push(crate::i18n::tr_args(
            "ui.tips.armor_defense",
            &[("defense", &spec.defense.to_string())],
        ));
    }
    let tool = reg.modular_tool(stack);
    if tool.is_some_and(|t| t.blade.is_none()) {
        lines.push(crate::i18n::tr("ui.tips.tool_assemble"));
    }
    let tool_parts = tool.map(|t| t.parts()).unwrap_or_default();
    for module in (parts.into_iter())
        .chain(tool_parts)
        .chain(reg.work_modules(stack))
    {
        if let Some(id) = reg.id(&module) {
            lines.push(crate::i18n::tr_args(
                "ui.tips.module",
                &[("name", &reg.get(id).name)],
            ));
        }
    }
    if let Some(tip) = crate::tips_enchant::build(reg, stack) {
        lines.extend(tip.affixes.into_iter().map(|affix| affix.text));
        lines.extend(tip.synergies);
        lines.extend(tip.summary);
    }
    crate::tips_storage::append_storage_lines(&mut lines, reg, stack);
    lines
}
