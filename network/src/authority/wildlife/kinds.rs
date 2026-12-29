//! 底座的生物种类表。

use super::*;

/// 底座种类接上选装玩法包的种类。
pub(super) fn with_base<'a>(extra: &[(&'a str, ActorSpec)]) -> Vec<(&'a str, ActorSpec)> {
    let mut base: Vec<(&'a str, ActorSpec)> = [
        // 按名称排序，与注册表冻结后的编号一致。
        (mw_transport::BOAT_KIND, vehicles::BOAT_SPEC),
        (mw_transport::CART_KIND, vehicles::CART_SPEC),
        (mw_transport::CART_CHEST_KIND, vehicles::CART_SPEC),
        (mw_transport::CART_FURNACE_KIND, vehicles::CART_SPEC),
        (mw_transport::CART_HOPPER_KIND, vehicles::CART_SPEC),
        (mw_transport::CART_TNT_KIND, vehicles::CART_SPEC),
        (mw_crew::DRONE_KIND, crew::DRONE_SPEC),
        (mw_crew::TRUCK_KIND, crew::TRUCK_SPEC),
        (mw_transport::MOUNT_KIND, vehicles::MOUNT_SPEC),
        (mw_village::PACK_BEAST_KIND, wandering::PACK_BEAST_SPEC),
        (
            mw_mainline::ENTITY_RIFT_SENTINEL,
            crate::authority::mainline::combat_boss::RIFT_SENTINEL_SPEC,
        ),
        (
            mw_mainline::ENTITY_SANCTUM_WARDEN,
            crate::authority::mainline::combat_boss::SANCTUM_WARDEN_SPEC,
        ),
        (mw_village::VILLAGER_KIND, village::VILLAGER_SPEC),
        (WANDERER, WANDERER_SPEC),
        (mw_village::WANDERING_TRADER_KIND, wandering::WANDERING_SPEC),
    ]
    .into_iter()
    .chain(ecology::BASE_ECOLOGY_SPECS)
    .collect();
    base.sort_by_key(|(name, _)| *name);
    base.into_iter().chain(extra.iter().copied()).collect()
}
