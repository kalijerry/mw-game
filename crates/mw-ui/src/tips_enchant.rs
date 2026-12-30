//! 物品提示共用的铭刻读数、词条和共鸣文案。

use mw_items::armor::{ARMOR_KINDS, ARMOR_SLOTS};
use mw_items::enchant::{
    active_synergies, active_synergies_across, effective_capacity, find_enchant, is_enchant_active,
    used_capacity, EnchantData, EnchantEntry, SynergyId, TargetKind, ENCH_VERSION, MAX_IMPRINTS,
    SYNERGIES,
};
use mw_items::enchant_stats::durability_permille;
use mw_items::{ItemRegistry, ItemStack};

use crate::i18n::{tr, tr_args};
use crate::tips::roman_level;

pub(crate) struct AffixTip {
    pub(crate) text: String,
    pub(crate) is_curse: bool,
}

pub(crate) struct EnchantTip {
    pub(crate) affixes: Vec<AffixTip>,
    pub(crate) synergies: Vec<String>,
    pub(crate) summary: Option<String>,
}

pub(crate) fn build(reg: &ItemRegistry, stack: ItemStack) -> Option<EnchantTip> {
    build_with_armor(reg, stack, None)
}

pub(crate) fn build_with_armor(
    reg: &ItemRegistry,
    stack: ItemStack,
    armor: Option<(usize, &[Option<ItemStack>; ARMOR_SLOTS])>,
) -> Option<EnchantTip> {
    let data = reg.enchant_data(stack).ok().flatten()?;
    if data.version != ENCH_VERSION || data.is_empty() {
        return None;
    }
    let summary = reg
        .enchant_target(stack.item)
        .map(|target| summary(target, &data));
    if data.entries.is_empty() && summary.is_none() {
        return None;
    }
    let affixes = data.entries.iter().map(affix_tip).collect();
    let mut synergies: Vec<_> = active_synergies(&data.entries)
        .into_iter()
        .map(|id| synergy_line(id, "ui.tips.synergy"))
        .collect();
    if let Some((slot, worn)) = armor {
        synergies.extend(
            cross_armor_synergies(reg, slot, worn, &data)
                .into_iter()
                .map(|id| synergy_line(id, "ui.tips.worn_synergy")),
        );
    }
    Some(EnchantTip {
        affixes,
        synergies,
        summary,
    })
}

fn cross_armor_synergies(
    reg: &ItemRegistry,
    hovered: usize,
    worn: &[Option<ItemStack>; ARMOR_SLOTS],
    data: &EnchantData,
) -> Vec<SynergyId> {
    let armor_at = |slot: usize| {
        let stack = worn.get(slot).copied().flatten()?;
        let spec = reg.get(stack.item).armor?;
        (ARMOR_KINDS[slot] == spec.slot).then_some(stack)
    };
    if !armor_at(hovered).is_some_and(|stack| definitely_active(reg, stack, data)) {
        return Vec::new();
    }

    let others: [Option<EnchantData>; ARMOR_SLOTS] = std::array::from_fn(|slot| {
        if slot == hovered {
            return None;
        }
        let stack = armor_at(slot)?;
        reg.enchant_data(stack)
            .ok()
            .flatten()
            .filter(|data| definitely_active(reg, stack, data))
    });
    let mut entries = others.each_ref().map(|other| {
        other
            .as_ref()
            .map_or(&[][..], |other| other.entries.as_slice())
    });
    entries[hovered] = &data.entries;

    let mut active = active_synergies_across(&entries);
    let has = |id: &str| {
        data.entries
            .iter()
            .any(|entry| entry.level > 0 && entry.id == id)
    };
    active.retain(|id| {
        SYNERGIES.iter().any(|synergy| {
            // 悬停件只提供其中一条时，另一条必须来自别的在身护甲。
            synergy.id == *id && synergy.cross_armor && has(synergy.first) != has(synergy.second)
        })
    });
    active
}

fn definitely_active(reg: &ItemRegistry, stack: ItemStack, data: &EnchantData) -> bool {
    // 背包没有权威迟滞状态，只采用即使先前暂停也能生效的装备。
    data.version == ENCH_VERSION
        && is_enchant_active(
            durability_permille(reg, stack),
            true,
            data.contains("curse_unstable"),
        )
}

fn affix_tip(entry: &EnchantEntry) -> AffixTip {
    let definition = find_enchant(&entry.id);
    let is_curse = definition.is_some_and(|affix| affix.is_curse);
    let key = format!("ui.enchant.affix.{}", entry.id);
    let localized = tr(&key);
    let name = if localized == key {
        definition.map_or_else(|| entry.id.clone(), |affix| affix.name.to_owned())
    } else {
        localized
    };
    let level = roman_level(entry.level);
    let text = if is_curse {
        tr_args("ui.tips.enchant_curse", &[("name", &name)])
    } else if level.is_empty() {
        name
    } else {
        format!("{name} {level}")
    };
    AffixTip { text, is_curse }
}

fn synergy_line(id: SynergyId, key: &str) -> String {
    let name = tr(match id {
        SynergyId::MoltenMagnet => "ui.enchant.syn.molten_magnet",
        SynergyId::VeinSilk => "ui.enchant.syn.vein_silk",
        SynergyId::FrostMagma => "ui.enchant.syn.frost_magma",
        SynergyId::WindGlide => "ui.enchant.syn.wind_glide",
        SynergyId::EchoDash => "ui.enchant.syn.echo_dash",
        SynergyId::ThornShock => "ui.enchant.syn.thorn_shock",
        SynergyId::EarthMend => "ui.enchant.syn.earth_mend",
        SynergyId::ArtisanBeat => "ui.enchant.syn.artisan_beat",
    });
    tr_args(key, &[("name", &name)])
}

fn summary(target: TargetKind, data: &EnchantData) -> String {
    let capacity = tr_args(
        "ui.tips.enchant_capacity",
        &[
            ("used", &used_capacity(data).to_string()),
            ("max", &effective_capacity(target, data).to_string()),
        ],
    );
    let imprints = if target == TargetKind::Scroll {
        tr_args(
            "ui.tips.enchant_imprints_inherited",
            &[
                ("used", &data.imprints_used.to_string()),
                ("max", &MAX_IMPRINTS.to_string()),
            ],
        )
    } else {
        let left = MAX_IMPRINTS.saturating_sub(data.imprints_used);
        tr_args(
            "ui.tips.enchant_imprints_left",
            &[
                ("left", &left.to_string()),
                ("max", &MAX_IMPRINTS.to_string()),
            ],
        )
    };
    format!("{capacity} · {imprints}")
}
