//! 体征环境中的细雪、轻皮甲免疫、火焰/蓝焰接触与状态效果伤害修正辅助。

use super::super::state::AuthorityState;
use mw_mod_vitals::{is_light_leather_armor, is_light_leather_boots, StatusEffects, StatusKind};
use mw_session::PlayerId;
use mw_world::{fire_damage_for, POWDER_SNOW_BLOCK};

/// 查询玩家当前是否穿戴任意轻皮甲部件（免疫冻伤）。
pub(super) fn has_light_leather_armor(st: &AuthorityState, player: PlayerId) -> bool {
    let reg = st.players.registry();
    st.players.state.core(player.0).is_some_and(|core| {
        core.active()
            .armor
            .slots()
            .iter()
            .flatten()
            .any(|stack| is_light_leather_armor(&reg.get(stack.item).key))
    })
}

/// 查询玩家当前是否穿戴轻靴（可站在细雪表面并攀降）。
#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn has_light_boots(st: &AuthorityState, player: PlayerId) -> bool {
    let reg = st.players.registry();
    st.players.state.core(player.0).is_some_and(|core| {
        core.active()
            .armor
            .slots()
            .iter()
            .flatten()
            .any(|stack| is_light_leather_boots(&reg.get(stack.item).key))
    })
}

/// 方块名是否为细雪。
pub(super) fn is_powder_snow_name(name: Option<&str>) -> bool {
    name == Some(POWDER_SNOW_BLOCK)
}

/// 方块名对应的接触火焰伤害点数（低温蓝焰高于普通火焰）。
#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn fire_contact_damage(name: Option<&str>) -> u32 {
    name.map_or(0, fire_damage_for)
}

/// 按定时状态效果修正火焰与岩浆伤害：防火生效时免疫（返回 `0`），否则原样返回。
pub(in crate::authority) fn adjusted_fire_damage(raw_dmg: u32, effects: &StatusEffects) -> u32 {
    if effects.fire_damage_multiplier() == 0.0 {
        0
    } else {
        raw_dmg
    }
}

/// 按定时状态效果修正跌落伤害：缓降生效时免摔伤（返回 `0`），否则原样返回。
pub(in crate::authority) fn adjusted_fall_damage(raw_dmg: u32, effects: &StatusEffects) -> u32 {
    if effects.fall_damage_negated() {
        0
    } else {
        raw_dmg
    }
}

/// 判断氧气耗尽后是否应当溺水：水下呼吸生效时免溺水，否则仅在 `air == 0` 时溺水。
pub(in crate::authority) fn should_drown(air: u32, effects: &StatusEffects) -> bool {
    air == 0 && !effects.has(StatusKind::WaterBreathing)
}

/// 推进定时状态效果容器并返回 `(new_hp, delta)`：
/// - 再生回复封顶到 `max_hp`（不压低已有超出上限的生命值）；
/// - 中毒扣血对存活目标（`hp > 0`）最低保留 `1` HP，不直接致死；
/// - `hp == 0` 时仍推进效果计时但不改变生命值。
#[cfg(test)]
pub(in crate::authority::life_env) fn apply_effect_tick_hp(
    hp: u32,
    max_hp: u32,
    elapsed_ms: u64,
    effects: &mut StatusEffects,
) -> (u32, i64) {
    let tick = effects.tick(elapsed_ms);
    if hp == 0 {
        return (0, 0);
    }
    let healed = if tick.heal > 0 {
        hp.saturating_add(tick.heal).min(max_hp.max(hp))
    } else {
        hp
    };
    let after_poison = if tick.poison_damage > 0 {
        healed.saturating_sub(tick.poison_damage).max(1)
    } else {
        healed
    };
    let delta = i64::from(after_poison) - i64::from(hp);
    (after_poison, delta)
}
