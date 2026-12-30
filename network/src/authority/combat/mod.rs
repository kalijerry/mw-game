//! 服务端选装战斗的接线。启用 `combat` 特性（默认开）时接 `on`，否则接什么都不做的 `off`，
//! 调用方不关心特性。

#[cfg(feature = "combat")]
mod on;
#[cfg(feature = "combat")]
pub(super) use on::*;

pub(in crate::authority) mod base_combat;
mod base_combat_extra;
pub(in crate::authority) mod difficulty;
#[cfg(not(feature = "combat"))]
mod off;
#[cfg(not(feature = "combat"))]
pub(super) use off::*;

/// 自然生成和指令召唤用同一份判断。战斗包的工作犬和瞬移幼体都不攻击玩家。
pub(super) fn is_hostile(kind: &str) -> bool {
    #[cfg(feature = "combat")]
    if mw_mod_combat::host::MOB_KINDS.contains(&kind)
        && kind != mw_mod_combat::host::MOB_BLINKER_KIND
    {
        return true;
    }
    if crate::authority::wildlife::ecology::is_base_night_mob(kind) {
        return true;
    }
    matches!(
        kind,
        mw_mainline::ENTITY_RIFT_SENTINEL | mw_mainline::ENTITY_SANCTUM_WARDEN
    )
}
