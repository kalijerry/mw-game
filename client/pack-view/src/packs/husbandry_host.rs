//! 畜牧准星文字：饲槽的存量与产出、栅栏、牲畜的圈养与状态。规则在 `mw-mod-husbandry`。

use crate::look_extra::LookLine;
use crate::packs::husbandry_data::{
    display_name, ANIMAL_DAIRY_KIND, ANIMAL_FLEECE_KIND, FODDER_ITEM, PEN_FENCE_BLOCK, TROUGH_BLOCK,
};
use mw_mod_husbandry::host::HusbandryHost;
use mw_mod_husbandry::Pasture;
use mw_world::BlockPos;

pub(crate) fn format_look_block(pasture: &Pasture, pos: BlockPos, block_id: &str) -> Vec<LookLine> {
    if block_id == PEN_FENCE_BLOCK {
        return vec![LookLine::detail(crate::i18n::tr("play.husbandry.fence"))];
    }
    if block_id != TROUGH_BLOCK {
        return Vec::new();
    }
    let Some(entry) = pasture.pen([pos.x, pos.y, pos.z]) else {
        return vec![LookLine::brief(crate::i18n::tr(
            "play.husbandry.empty_trough",
        ))];
    };
    let fodder = entry.trough.0.get(FODDER_ITEM).copied().unwrap_or(0);
    let prod: u32 = entry.produced.values().sum();
    let (used_s, cap_s) = (
        entry.pen.occupied().to_string(),
        entry.pen.capacity().to_string(),
    );
    let (fodder_s, prod_s) = (fodder.to_string(), prod.to_string());
    vec![
        LookLine::brief(crate::i18n::tr_args(
            "play.husbandry.pen",
            &[("used", &used_s), ("cap", &cap_s)],
        )),
        LookLine::brief(crate::i18n::tr_args(
            "play.husbandry.fodder",
            &[("count", &fodder_s)],
        )),
        LookLine::detail(crate::i18n::tr_args(
            "play.husbandry.produced",
            &[("count", &prod_s)],
        )),
    ]
}

pub(crate) fn format_look_actor(
    host: &HusbandryHost,
    actor_id: u64,
    kind_name: &str,
    now_ms: u64,
) -> Vec<LookLine> {
    let Some(label) = display_name(kind_name) else {
        return Vec::new();
    };
    let pasture = host.pasture();
    let mut lines = match pasture
        .pens()
        .values()
        .find(|p| p.actors.contains(&actor_id))
    {
        Some(entry) => {
            let fodder = entry
                .trough
                .0
                .get(FODDER_ITEM)
                .copied()
                .unwrap_or(0)
                .to_string();
            vec![LookLine::brief(crate::i18n::tr_args(
                "play.husbandry.in_pen",
                &[("label", &label), ("fodder", &fodder)],
            ))]
        }
        None => vec![LookLine::brief(crate::i18n::tr_args(
            "play.husbandry.free",
            &[("label", &label)],
        ))],
    };
    let status = host.animal_status(actor_id, now_ms);
    if let Some(rem) = status.juvenile_remaining_ms {
        let sec = rem.div_ceil(1_000).to_string();
        lines.push(LookLine::detail(crate::i18n::tr_args(
            "play.husbandry.status.juvenile",
            &[("sec", &sec)],
        )));
        return lines;
    }
    if status.in_love {
        lines.push(LookLine::detail(crate::i18n::tr(
            "play.husbandry.status.in_love",
        )));
    }
    let cooldown_line = match kind_name {
        ANIMAL_DAIRY_KIND if status.milk_cooldown_ms > 0 => {
            let sec = status.milk_cooldown_ms.div_ceil(1_000).to_string();
            Some(crate::i18n::tr_args(
                "play.husbandry.status.milk_wait",
                &[("sec", &sec)],
            ))
        }
        ANIMAL_DAIRY_KIND => Some(crate::i18n::tr("play.husbandry.status.milk_ready")),
        ANIMAL_FLEECE_KIND if status.wool_cooldown_ms > 0 => {
            let sec = status.wool_cooldown_ms.div_ceil(1_000).to_string();
            Some(crate::i18n::tr_args(
                "play.husbandry.status.wool_wait",
                &[("sec", &sec)],
            ))
        }
        ANIMAL_FLEECE_KIND => Some(crate::i18n::tr("play.husbandry.status.wool_ready")),
        _ => None,
    };
    if let Some(text) = cooldown_line {
        lines.push(LookLine::detail(text));
    }
    lines
}
