//! 铭刻附魔桌面视图组装器：共鸣阵、3 路线候选卡与汇总入口（融合/祛魔预览见 `enchant_preview`）。

use mw_items::enchant::{
    active_synergies, cost_reroll, find_enchant, EnchantData, Lineage, RouteKind, COUNT_CAP,
    MAX_IMPRINTS, SYNERGIES,
};
use mw_items::{ItemRegistry, ItemStack, PlayerInv};
use mw_play::{catalyst_item, EnchantStation, Mode, ResonanceSummary, RouteOffer, VoxelGame};
use mw_ui::enchant_screen::{
    AffixView, CatalystView, EnchantTab, EnchantView, LineageShare, OfferCardView, ResonanceView,
};
use mw_ui::i18n::{item_def_name, tr, tr_args};
use mw_world::BlockPos;

use super::enchant::Open;
use super::enchant_preview::{
    build_cleanse_entries, build_reforge_pool_preview, build_reforge_preview,
};

pub(super) fn station_tab(station: EnchantStation) -> EnchantTab {
    match station {
        EnchantStation::InscriptionTable => EnchantTab::Inscribe,
        EnchantStation::FusionForge => EnchantTab::Reforge,
        EnchantStation::DisenchantBasin => EnchantTab::Cleanse,
    }
}

pub(super) fn station_title(station: EnchantStation) -> String {
    tr(match station {
        EnchantStation::InscriptionTable => "ui.enchant.tab.inscribe",
        EnchantStation::FusionForge => "ui.enchant.tab.reforge",
        EnchantStation::DisenchantBasin => "ui.enchant.tab.cleanse",
    })
}

pub(super) fn count_item_key(reg: &ItemRegistry, player: &PlayerInv, key: &str) -> u32 {
    reg.id(key).map_or(0, |id| player.inv.count(id))
}

pub(super) fn item_name_by_key(reg: &ItemRegistry, key: &str) -> String {
    reg.id(key)
        .map_or_else(|| key.to_owned(), |id| item_def_name(reg.get(id)))
}

pub(super) fn to_affixes(data: &EnchantData) -> Vec<AffixView> {
    let syns = active_synergies(&data.entries);
    data.entries
        .iter()
        .map(|e| {
            let def = find_enchant(&e.id);
            let tags = SYNERGIES
                .iter()
                .filter(|s| syns.contains(&s.id) && (s.first == e.id || s.second == e.id))
                .map(|s| s.name.to_owned())
                .collect();
            AffixView {
                id: e.id.clone(),
                name: def.map_or_else(|| e.id.clone(), |d| d.name.to_owned()),
                level: e.level,
                max_level: def.map_or(1, |d| d.max_level),
                is_curse: def.is_some_and(|d| d.is_curse),
                synergy_tags: tags,
            }
        })
        .collect()
}

fn read_ench(reg: &ItemRegistry, stack: Option<ItemStack>) -> EnchantData {
    stack
        .and_then(|s| reg.enchant_data(s).ok().flatten())
        .unwrap_or_default()
}

fn build_resonance(res: &ResonanceSummary) -> ResonanceView {
    let lineages = Lineage::ALL
        .iter()
        .map(|l| LineageShare {
            id: l.id().to_owned(),
            label: l.label().to_owned(),
            permille: res.weights_permille[l.index()],
            power: res.lineage_power[l.index()],
        })
        .collect();
    let catalysts = res
        .catalysts
        .iter()
        .map(|c| CatalystView {
            name: c.block.to_owned(),
            lineage_label: c.lineage.label().to_owned(),
            counted: c.counted,
            raw_count: c.raw_count,
            cap: COUNT_CAP,
            power: c.power,
        })
        .collect();
    ResonanceView {
        total_power: res.total_power,
        tier: res.tier,
        forbidden_unlocked: res.forbidden_unlocked,
        lineages,
        catalysts,
    }
}

fn build_offers(
    offers: &[RouteOffer],
    reg: &ItemRegistry,
    player: &PlayerInv,
    player_xp: u64,
    is_inscription_table: bool,
) -> Vec<OfferCardView> {
    offers
        .iter()
        .enumerate()
        .map(|(i, o)| {
            let cat_key = catalyst_item(o.catalyst_lineage);
            let cat_have = count_item_key(reg, player, cat_key);
            let cat_name = item_name_by_key(reg, cat_key);
            let title = tr(match o.kind {
                RouteKind::Steady => "ui.enchant.route.steady",
                RouteKind::Specialized => "ui.enchant.route.specialized",
                RouteKind::Forbidden => "ui.enchant.route.forbidden",
            });
            let data = EnchantData {
                entries: o.entries.clone(),
                ..EnchantData::default()
            };
            let affixes = to_affixes(&data);
            let has_curse = affixes.iter().any(|a| a.is_curse);
            let locked_reason = if !is_inscription_table {
                Some(tr("ui.enchant.need_inscription_table"))
            } else if player_xp < o.xp_cost {
                Some(tr("ui.enchant.err.low_xp"))
            } else if cat_have < o.catalyst_count {
                Some(tr_args(
                    "ui.enchant.err.low_catalyst",
                    &[("item", &cat_name)],
                ))
            } else {
                None
            };
            OfferCardView {
                route_index: i as u8,
                title,
                xp_cost: o.xp_cost,
                catalyst_name: cat_name,
                catalyst_count: o.catalyst_count,
                catalyst_have: cat_have,
                affixes,
                has_curse,
                curse_warning: has_curse.then(|| tr("ui.enchant.curse_warning")),
                affordable: locked_reason.is_none(),
                locked_reason,
            }
        })
        .collect()
}

/// 从单机状态组装完整 [`EnchantView`]。
pub(super) fn build_enchant_view(
    game: &VoxelGame,
    open: &Open,
    reg: &ItemRegistry,
    player: &PlayerInv,
    mode: Mode,
) -> EnchantView {
    let arr_pos = [open.pos.x, open.pos.y, open.pos.z];
    let progress = game.player_progress();
    let (retune_xp, retune_key, retune_qty) = cost_reroll();
    let retune_have = count_item_key(reg, player, retune_key);
    let can_retune = open.station == EnchantStation::InscriptionTable
        && progress.xp >= retune_xp
        && retune_have >= retune_qty;

    let target_stack = open.target_slot.and_then(|s| player.inv.get(s));
    let secondary_stack = open.secondary_slot.and_then(|s| player.inv.get(s));
    let target_ench = read_ench(reg, target_stack);
    let secondary_ench = read_ench(reg, secondary_stack);

    let (res_summary, raw_offers) = if let Some(slot) = open.target_slot {
        match game.preview_enchant(arr_pos, slot as u16, player, mode) {
            Ok((r, o)) => (r, o),
            Err(_) => (game.scan_enchant_resonance(arr_pos), Vec::new()),
        }
    } else {
        (game.scan_enchant_resonance(arr_pos), Vec::new())
    };
    let offers = build_offers(
        &raw_offers,
        reg,
        player,
        progress.xp,
        open.station == EnchantStation::InscriptionTable,
    );

    let reforge_preview = build_reforge_preview(
        open,
        reg,
        player,
        progress.xp,
        target_stack,
        &target_ench,
        &secondary_ench,
    );
    let reforge_pool_preview = build_reforge_pool_preview(
        open,
        reg,
        progress.xp,
        target_stack,
        &target_ench,
        &res_summary,
    );
    let cleanse_entries =
        build_cleanse_entries(open, reg, player, progress.xp, target_stack, &target_ench);

    EnchantView {
        tab: open.tab,
        station_title: station_title(open.station),
        player_xp: progress.xp,
        display_level: progress.display_level(),
        retune_xp,
        retune_catalyst: format!("{} ×{retune_qty}", item_name_by_key(reg, retune_key)),
        can_retune,
        target_slot: open.target_slot,
        secondary_slot: open.secondary_slot,
        target_affixes: to_affixes(&target_ench),
        secondary_affixes: to_affixes(&secondary_ench),
        target_imprints: target_ench.imprints_used,
        max_imprints: MAX_IMPRINTS,
        resonance: build_resonance(&res_summary),
        offers,
        reforge_mode: open.reforge_mode,
        selected_affix: open.selected_affix.clone(),
        locked_affixes: open.locked_affixes.clone(),
        reforge_preview,
        reforge_pool_preview,
        cleanse_entries,
        feedback: open.feedback.clone(),
    }
}

pub(super) fn block_matches_station(
    game: &VoxelGame,
    pos: BlockPos,
    station: EnchantStation,
) -> bool {
    game.block(pos)
        .and_then(|b| mw_world::BlockRegistry::def(game.registry(), b))
        .is_some_and(|d| d.name == mw_play::station_block(station))
}
