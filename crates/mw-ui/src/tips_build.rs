//! 从 `ItemStack` 组装富文本分层提示卡（护甲/食物/耐久/工作模组/铭刻词条与共鸣/高级提示）。

use mw_items::{Category, ItemRegistry, ItemStack};

use crate::draw::{Color, DrawList, IconKind};
use crate::tips::{advanced, category_text, food_group_text, format_permille_pct};
use crate::tips_card::{draw_rich_tooltip, RichTipRow, RichTooltip};
use crate::tips_enchant::EnchantTip;

fn category_badge_color(cat: Category) -> Color {
    match cat {
        Category::Tool => Color::rgb(0x4a9ed4),
        Category::Device => Color::rgb(0xd99238),
        Category::Block => Color::rgb(0x69a368),
        Category::Material => Color::rgb(0x9a7ad9),
        Category::Other => Color::rgb(0x8893a4),
        Category::SpawnEgg => Color::rgb(0x56a37f),
    }
}

fn food_group_color(group: &str) -> Color {
    match group {
        "grain" => Color::rgb(0xd4a44a),
        "produce" => Color::rgb(0x4ea864),
        "meat_egg" => Color::rgb(0xd46a52),
        "dairy" => Color::rgb(0x69addb),
        "plant_protein" => Color::rgb(0x74b87e),
        _ => Color::rgb(0x9aa4b2),
    }
}

/// 从 `ItemStack` 组装富文本提示卡并绘制于 `(x, y)` 附近（自动避让屏幕边缘）。
pub fn draw_item_tooltip(
    out: &mut DrawList,
    reg: &ItemRegistry,
    stack: ItemStack,
    x: f32,
    y: f32,
    screen: (f32, f32),
) {
    let tip = crate::tips_enchant::build(reg, stack);
    draw_item_tooltip_with_enchant(out, reg, stack, x, y, screen, tip);
}

pub(crate) fn draw_item_tooltip_with_enchant(
    out: &mut DrawList,
    reg: &ItemRegistry,
    stack: ItemStack,
    x: f32,
    y: f32,
    screen: (f32, f32),
    enchant: Option<EnchantTip>,
) {
    let tokens = out.look.tokens();
    let def = reg.get(stack.item);
    let mut rows = Vec::new();
    let mut need_div = false;

    if let Some(weapon) = &def.weapon {
        need_div = true;
        rows.push(RichTipRow::IconLine {
            icon: IconKind::Power,
            color: tokens.func_danger.fg,
            text: crate::i18n::tr_args(
                "ui.tips.weapon_damage",
                &[("damage", &weapon.base_damage.to_string())],
            ),
            mono: true,
        });
        rows.push(RichTipRow::IconLine {
            icon: IconKind::Info,
            color: tokens.text_secondary,
            text: crate::i18n::tr_args(
                "ui.tips.weapon_cooldown",
                &[("ms", &weapon.attack_cooldown_ms.to_string())],
            ),
            mono: true,
        });
        if weapon.sweep {
            rows.push(RichTipRow::IconLine {
                icon: IconKind::Star,
                color: tokens.accent_primary.fg,
                text: crate::i18n::tr("ui.tips.weapon_sweep"),
                mono: false,
            });
        }
        if weapon.shield_break {
            rows.push(RichTipRow::IconLine {
                icon: IconKind::Warn,
                color: tokens.func_power.fg,
                text: crate::i18n::tr("ui.tips.weapon_shield_break"),
                mono: false,
            });
        }
    }

    if let Some(armor) = &reg.armor_spec(stack) {
        need_div = true;
        rows.push(RichTipRow::IconLine {
            icon: IconKind::Lock,
            color: tokens.accent_primary.fg,
            text: crate::i18n::tr_args(
                "ui.tips.armor_defense",
                &[("defense", &armor.defense.to_string())],
            ),
            mono: true,
        });
        if armor.toughness > 0 {
            rows.push(RichTipRow::IconLine {
                icon: IconKind::Star,
                color: tokens.text_primary,
                text: crate::i18n::tr_args(
                    "ui.tips.armor_toughness",
                    &[("toughness", &armor.toughness.to_string())],
                ),
                mono: true,
            });
        }
        if armor.knockback_resistance_permille > 0 {
            let pct = format_permille_pct(armor.knockback_resistance_permille);
            rows.push(RichTipRow::IconLine {
                icon: IconKind::Check,
                color: tokens.func_logistics.fg,
                text: crate::i18n::tr_args("ui.tips.armor_knockback", &[("pct", &pct)]),
                mono: true,
            });
        }
    }

    if let Some(food) = &def.food {
        need_div = true;
        let sat = format!("{:.1}", food.effective_saturation_milli() as f32 / 1000.0);
        rows.push(RichTipRow::IconLine {
            icon: IconKind::Plus,
            color: tokens.func_logistics.fg,
            text: crate::i18n::tr_args(
                "ui.tips.food_stats",
                &[("satiety", &food.satiety.to_string()), ("sat", &sat)],
            ),
            mono: true,
        });
        if !food.groups.is_empty() {
            let joined = food
                .groups
                .iter()
                .map(|g| food_group_text(g))
                .collect::<Vec<_>>()
                .join(" / ");
            let g_color = food
                .groups
                .first()
                .map_or(tokens.text_secondary, |g| food_group_color(g));
            rows.push(RichTipRow::IconLine {
                icon: IconKind::Info,
                color: g_color,
                text: crate::i18n::tr_args("ui.tips.food_groups", &[("groups", &joined)]),
                mono: false,
            });
        }
    }

    if let Some((cur, max)) = reg
        .tool_durability(stack)
        .or_else(|| reg.armor_durability(stack))
    {
        need_div = true;
        rows.push(RichTipRow::Durability {
            cur,
            max,
            label: crate::i18n::tr_args(
                "ui.tips.durability",
                &[("cur", &cur.to_string()), ("max", &max.to_string())],
            ),
        });
    }

    let parts = reg.modular_armor(stack);
    if parts.as_ref().is_some_and(|w| w.guard().is_none()) {
        need_div = true;
        rows.push(RichTipRow::IconLine {
            icon: IconKind::Info,
            color: tokens.text_secondary,
            text: crate::i18n::tr("ui.tips.armor_assemble"),
            mono: false,
        });
    }
    let parts = parts.map(|w| w.parts()).unwrap_or_default();
    for module in parts.into_iter().chain(reg.work_modules(stack)) {
        if let Some(id) = reg.id(&module) {
            need_div = true;
            rows.push(RichTipRow::IconLine {
                icon: IconKind::Gear,
                color: tokens.func_process.fg,
                text: crate::i18n::tr_args("ui.tips.module", &[("name", &reg.get(id).name)]),
                mono: false,
            });
        }
    }

    if let Some(tip) = enchant {
        if need_div {
            rows.push(RichTipRow::Divider);
        }
        need_div = true;
        for affix in tip.affixes {
            let (icon, color) = if affix.is_curse {
                (IconKind::Warn, tokens.func_danger.fg)
            } else {
                (IconKind::Star, tokens.func_vault.fg)
            };
            rows.push(RichTipRow::IconLine {
                icon,
                color,
                text: affix.text,
                mono: false,
            });
        }
        for text in tip.synergies {
            rows.push(RichTipRow::IconLine {
                icon: IconKind::Power,
                color: tokens.accent_primary.fg,
                text,
                mono: false,
            });
        }
        if let Some(text) = tip.summary {
            rows.push(RichTipRow::Footer(text));
        }
    }

    crate::tips_storage::append_storage_rows(&mut rows, &mut need_div, reg, stack, tokens);

    if advanced() {
        if need_div {
            rows.push(RichTipRow::Divider);
        }
        let cat = category_text(def.category);
        rows.push(RichTipRow::Footer(crate::i18n::tr_args(
            "ui.tips.category",
            &[("category", &cat)],
        )));
        rows.push(RichTipRow::Footer(crate::i18n::tr_args(
            "ui.tips.max_stack",
            &[("count", &def.max_stack.to_string())],
        )));
    }

    let tip = RichTooltip {
        title: crate::i18n::item_def_name(def),
        badge: Some((
            category_text(def.category),
            category_badge_color(def.category),
        )),
        subtitle: Some(mw_core::names::standard_name(&def.key)),
        rows,
    };
    draw_rich_tooltip(out, &tip, x, y, screen);
}
