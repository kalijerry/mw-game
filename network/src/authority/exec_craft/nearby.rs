//! 服务端权威发现玩家触达范围内、有锁权限且可用的附近箱子，并汇总可用于合成配方的数量。

use crate::authority::state::AuthorityState;
use mw_actions::reach::{block_reach, check_reach};
use mw_coord::Coord;
use mw_items::fill_plan::sort_container_coords;
use mw_mod_containers::fill_pull::MAX_FILL_CONTAINERS;
use mw_session::PlayerId;
use std::collections::BTreeMap;

/// 按当前玩家的权威位姿、饰品触达加成与容器锁权限，筛选触达范围内的非空可用箱子。
///
/// 跳过熔炉、换算抽屉与空箱；按距离升序 + 坐标字典序排列并截断至 [`MAX_FILL_CONTAINERS`]。
pub(in crate::authority) fn discover(st: &AuthorityState, player: PlayerId) -> Vec<[Coord; 3]> {
    let Some(core) = st.players.core(player) else {
        return Vec::new();
    };
    let pose = st.player_pose(player);
    let feet = pose.map_or(core.pose.pos, |p| p.feet);
    let posture = pose.map_or_else(
        || mw_player::Posture::of(false, false),
        |p| mw_player::Posture::of(p.crouching, p.prone),
    );
    let eye_h = mw_player::PlayerConfig::default().eye_of(posture);
    let eye = [feet[0], feet[1] + f64::from(eye_h), feet[2]];
    let origin = feet.map(|v| v.floor() as Coord);
    let reach = block_reach() + core.active().loadout(st.players.registry()).reach_bonus() as f32;
    let mut coords: Vec<[Coord; 3]> = st
        .chests
        .containers
        .iter()
        .filter_map(|(&pos, chest)| {
            if chest.is_furnace() || chest.converting() {
                return None;
            }
            if chest.slots().iter().all(Option::is_none) {
                return None;
            }
            if !st.chests.containers.locks.allows(pos, player.0) {
                return None;
            }
            check_reach(eye, pos, reach).is_ok().then_some(pos)
        })
        .collect();
    sort_container_coords(origin, &mut coords);
    coords.truncate(MAX_FILL_CONTAINERS);
    coords
}

/// 汇总 [`discover`] 返回箱子内可用于合成填料与连锁合成的物品总量（按稳定物品键升序）。
pub(in crate::authority) fn stock(st: &AuthorityState, player: PlayerId) -> Vec<(String, u32)> {
    let coords = discover(st, player);
    let reg = st.chests.items();
    let mut totals: BTreeMap<String, u32> = BTreeMap::new();
    for pos in coords {
        let Some(chest) = st.chests.containers.get(pos) else {
            continue;
        };
        for stack in chest.slots().iter().flatten() {
            if stack.data.is_some() && !reg.is_grid_tool(stack.item) {
                continue;
            }
            let key = &reg.get(stack.item).key;
            if let Some(entry) = totals.get_mut(key) {
                *entry = entry.saturating_add(stack.count);
            } else {
                totals.insert(key.clone(), stack.count);
            }
        }
    }
    totals.into_iter().collect()
}
