//! 服务端护甲减伤与耐久损耗：与单机共用 `mw-items::ArmorStats` 与 `mw-mod-player::Op::DamageArmor`。

use super::state::AuthorityState;
use anyhow::{anyhow, Result};
use mw_mod_player::{Mode, Op, Plan, PlayerDomain, PlayerStage};
use mw_mod_vitals::DamageSource;
use mw_runtime::action::Domain;
use mw_session::PlayerId;

/// 按当前穿戴护甲计算减伤后的伤害值与待扣耐久的原始伤害。
///
/// 仅在生存模式且伤害来源不穿透护甲时生效；无护甲值时不记录磨损。
pub(super) fn mitigate_damage(
    state: &AuthorityState,
    player: PlayerId,
    amount: u32,
    cause: DamageSource,
) -> (u32, Option<u32>) {
    let amount = if cause == DamageSource::Fall {
        state.diet_buffs(player).fall_after(amount)
    } else {
        amount
    };
    let Some(core) = state.players.state.core(player.0) else {
        return (amount, None);
    };
    if !matches!(core.mode, Mode::Survival | Mode::Adventure) || cause.bypasses_armor() {
        return (amount, None);
    }
    let reg = state.players.registry();
    let armor_ench = core
        .active()
        .armor_enchant_summary(reg, state.suspended_armor(player));
    // 坠落减伤（`feather_drop` 与 `WindGlide`）仅在 `presence::fall::note_fall` 结算一次，避免双重减免。
    let amount = match cause {
        DamageSource::Lava => {
            let after_magma =
                mw_items::enchant::apply_magma_damage(amount, armor_ench.magma_reduction_permille);
            mw_items::enchant::ward_damage_after(
                after_magma,
                armor_ench.fire_ward_level,
                armor_ench.blast_ward_level,
                armor_ench.projectile_ward_level,
                mw_items::enchant::WardKind::Fire,
            )
        }
        DamageSource::Fire => mw_items::enchant::ward_damage_after(
            amount,
            armor_ench.fire_ward_level,
            armor_ench.blast_ward_level,
            armor_ench.projectile_ward_level,
            mw_items::enchant::WardKind::Fire,
        ),
        DamageSource::Explosion => mw_items::enchant::ward_damage_after(
            amount,
            armor_ench.fire_ward_level,
            armor_ench.blast_ward_level,
            armor_ench.projectile_ward_level,
            mw_items::enchant::WardKind::Blast,
        ),
        _ => amount,
    };
    if amount == 0 {
        return (0, None);
    }
    let armor = core
        .active()
        .armor_stats_enchanted(reg, state.suspended_armor(player));
    let reduced = armor.reduce_damage(amount);
    (reduced, (armor.defense > 0).then_some(amount))
}

/// 将一次已生效命中对应的护甲磨损合并到当前步骤的玩家差量中。
///
/// 与遗物/散落写入共用同一份 `PlayerStage` 时互不冲突：遗物搬运主背包，磨损仅改护甲槽。
pub(super) fn apply_armor_wear(
    state: &AuthorityState,
    player: PlayerId,
    raw_damage: u32,
    stage: &mut PlayerStage,
) -> Result<()> {
    let plan = Plan {
        player: player.0,
        op: Op::DamageArmor { raw_damage },
    };
    PlayerDomain::apply(&state.players.state, stage, &plan)
        .map_err(|r| anyhow!("armor wear rejected: {r:?}"))
}
