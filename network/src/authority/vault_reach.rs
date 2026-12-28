//! 库网操作够不够得着：站在跟前，拿着随身终端站在无线接入点的覆盖内，
//! 或带着插满核心的万象仪访问绑定过的网。

use super::state::AuthorityState;
use mw_coord::Coord;
use mw_mod_player::Mode;
use mw_session::PlayerId;
use mw_vault_host::{in_reach_of_point, POCKET_ITEM};
use mw_world::BlockPos;

pub(super) fn reaches(st: &AuthorityState, player: PlayerId, pos: [Coord; 3]) -> bool {
    super::factory_query::in_reach(st, player, pos)
        || through_omni(st, player, pos)
        || through_pocket(st, player, pos)
}

/// 够得着但不是站在跟前：靠的是随身终端。
pub(super) fn only_by_pocket(st: &AuthorityState, player: PlayerId, pos: [Coord; 3]) -> bool {
    !super::factory_query::in_reach(st, player, pos)
        && !through_omni(st, player, pos)
        && through_pocket(st, player, pos)
}

/// 站在终端跟前查看时，带着随身终端就绑定这张网并充满。
pub(super) fn dock(st: &mut AuthorityState, player: PlayerId, pos: [Coord; 3]) {
    let omni = st.tools.omni.can_vault(player) && has(st, player, mw_omni::ITEM);
    if !super::factory_query::in_reach(st, player, pos) || !(carried(st, player) || omni) {
        return;
    }
    if let Some(f) = st.factory.as_mut() {
        f.vault_dock(player.0, pos);
    }
}

fn carried(st: &AuthorityState, player: PlayerId) -> bool {
    has(st, player, POCKET_ITEM)
}

fn has(st: &AuthorityState, player: PlayerId, key: &str) -> bool {
    let Some(core) = st.players.core(player) else {
        return false;
    };
    st.players.registry().id(key).is_some_and(|id| {
        let modes = [Mode::Survival, Mode::Creative];
        modes.iter().any(|&m| core.inv(m).inv.count(id) > 0)
    })
}

/// 带着插满核心的万象仪：亲自绑定过的那张网在哪儿都打得开，不耗电。
fn through_omni(st: &AuthorityState, player: PlayerId, pos: [Coord; 3]) -> bool {
    st.tools.omni.can_vault(player)
        && has(st, player, mw_omni::ITEM)
        && st
            .factory
            .as_ref()
            .is_some_and(|f| f.vault_bound(player.0, pos))
}

fn through_pocket(st: &AuthorityState, player: PlayerId, pos: [Coord; 3]) -> bool {
    pocket_point(st, player, pos).is_some_and(|(within, _)| within)
}

/// 带着随身终端问一个能连的接入点时：够不够得着，和它的覆盖半径。
pub(super) fn pocket_point(
    st: &AuthorityState,
    player: PlayerId,
    pos: [Coord; 3],
) -> Option<(bool, i64)> {
    let f = st.factory.as_ref()?;
    if !(f.vault_is_point(pos) && f.vault_accepts(player.0, pos) && carried(st, player)) {
        return None;
    }
    let radius = f.vault_point_radius(pos);
    let feet = super::factory_query::feet_of(st, player)?.map(|v| v.floor() as Coord);
    let point = BlockPos::new(pos[0], pos[1], pos[2]);
    let feet = BlockPos::new(feet[0], feet[1], feet[2]);
    Some((in_reach_of_point(point, feet, radius), radius))
}
