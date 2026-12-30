//! 物品提示共用的铭刻读数、词条和共鸣文案。

use mw_items::enchant::{
    active_synergies, effective_capacity, find_enchant, used_capacity, EnchantData, EnchantEntry,
    SynergyId, TargetKind, ENCH_VERSION, MAX_IMPRINTS,
};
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
    let synergies = active_synergies(&data.entries)
        .into_iter()
        .map(synergy_line)
        .collect();
    Some(EnchantTip {
        affixes,
        synergies,
        summary,
    })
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

fn synergy_line(id: SynergyId) -> String {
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
    tr_args("ui.tips.synergy", &[("name", &name)])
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
