//! 不刷敌怪的区域：单机与服务端都从站点视图里取，再交给战斗宿主。

use mw_mod_magic::AltarView;
use mw_runtime::sites::SiteViews;
use mw_runtime::{Coord, World};

/// 现在生效的区域：中心格与半径，按站点位置升序。
pub fn quiet_zones(sim: &World) -> Vec<([Coord; 3], u32)> {
    let Some((_, views)) = sim.snapshot::<SiteViews<AltarView>>() else {
        return Vec::new();
    };
    views
        .iter()
        .filter(|(_, v)| v.calm_left_ms > 0)
        .map(|(p, v)| ([p.x, p.y, p.z], v.calm_radius))
        .collect()
}

/// 润泽仪式与生质灌溉装置正在保湿的区域。农田宿主每步取一次。
pub fn wet_zones(sim: &World) -> Vec<([Coord; 3], u32)> {
    sim.snapshot::<SiteViews<AltarView>>()
        .into_iter()
        .flat_map(|(_, views)| views.iter())
        .filter(|(_, v)| v.wet_left_ms > 0)
        .map(|(p, v)| ([p.x, p.y, p.z], v.wet_radius))
        .chain(
            sim.snapshot::<SiteViews<mw_mod_magic::CoreView>>()
                .into_iter()
                .flat_map(|(_, cores)| cores.iter())
                .filter(|(_, core)| core.irrigating)
                .map(|(p, _)| ([p.x, p.y, p.z], 3)),
        )
        .collect()
}

/// 丰收仪式正在生效的区域：（中心，半径）。农田宿主每步取一次。
pub fn bounty_zones(sim: &World) -> Vec<([Coord; 3], u32)> {
    let Some((_, views)) = sim.snapshot::<SiteViews<AltarView>>() else {
        return Vec::new();
    };
    views
        .iter()
        .filter(|(_, v)| v.bounty_left_ms > 0)
        .map(|(p, v)| ([p.x, p.y, p.z], v.bounty_radius))
        .collect()
}
