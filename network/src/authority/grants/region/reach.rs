//! 开放范围与模拟距离：上限、默认值，以及玩到一半的更改。

use super::Regions;
use crate::authority::{AuthorityGrants, OWNER};
use mw_session::PlayerId;

/// 服务端开放给每名玩家的范围。
#[derive(Clone, Copy, Debug)]
pub(super) struct Reach {
    /// 区块的水平与上下半径。
    pub(super) view: [u8; 2],
    /// 本机房主自己的半径；`None` 时和别人一样。
    owner: Option<[u8; 2]>,
    /// 显式配置的模拟距离上限；`None` 时取 `min(view[0], DEFAULT_SIM_DISTANCE)`。
    pub(super) sim: Option<u8>,
}

impl Default for Reach {
    fn default() -> Self {
        Self {
            view: DEFAULT_VIEW,
            owner: None,
            sim: None,
        }
    }
}

/// 默认开放范围，盖得住客户端默认视距 12。
pub const DEFAULT_VIEW: [u8; 2] = [12, 6];
/// 默认模拟距离上限（区块），不大于服务端水平视距。
pub const DEFAULT_SIM_DISTANCE: u8 = 8;
/// 开服者能设到的最大范围。
pub const MAX_VIEW: [u8; 2] = [24, 8];
/// 本机房主自己能看到的最大范围。地形只在本机内存里过一手，不走网络，可以比联机远。
///
/// 每拍有几处要把驻留区块全扫一遍，再远一拍就会超过 50 毫秒，世界跟着变慢。
pub const MAX_OWNER_VIEW: [u8; 2] = [32, 8];

impl Regions {
    pub(super) fn reach(&self) -> Reach {
        *self.reach.read().unwrap_or_else(|e| e.into_inner())
    }

    pub(super) fn set_reach(&self, reach: Reach) {
        *self.reach.write().unwrap_or_else(|e| e.into_inner()) = reach;
    }
}

impl AuthorityGrants {
    /// 设开放范围（水平、上下半径，区块），超出 [`MAX_VIEW`] 的按上限算。
    ///
    /// 立刻对所有在场玩家生效，但不会通知已经连上的客户端，它们仍按进服时的范围要区块。
    /// 独立服务端只在开服前设；本机单人世界由宿主改完再告诉自己的会话。
    pub fn set_view_radius(&self, view: [u8; 2]) {
        self.open_views(within(view, MAX_VIEW), None);
    }

    /// 设本机单人世界的开放范围：房主自己最多到 [`MAX_OWNER_VIEW`]，
    /// 从局域网进来的人仍不超过 [`MAX_VIEW`]。
    pub fn set_owner_view(&self, view: [u8; 2]) {
        self.open_views(within(view, MAX_VIEW), Some(within(view, MAX_OWNER_VIEW)));
    }

    fn open_views(&self, view: [u8; 2], owner: Option<[u8; 2]>) {
        let sim = self.regions.reach().sim.map(|cap| cap.clamp(1, view[0]));
        self.regions.set_reach(Reach { view, owner, sim });
        if let Ok(mut map) = self.regions.centers.write() {
            for (&player, w) in map.iter_mut() {
                w.update(w.center, self.view_of(player));
            }
        }
    }

    /// 设模拟距离上限（水平半径，区块），自动收敛到 `1..=view_radius[0]`。
    pub fn set_sim_distance(&self, radius_h: u8) {
        let reach = self.regions.reach();
        let sim = Some(radius_h.clamp(1, reach.view[0]));
        self.regions.set_reach(Reach { sim, ..reach });
    }

    /// 当前模拟距离上限（水平半径，区块），恒不大于 `view_radius[0]`。
    pub fn sim_distance(&self) -> u8 {
        let Reach { view, sim, .. } = self.regions.reach();
        sim.unwrap_or_else(|| view[0].min(DEFAULT_SIM_DISTANCE))
            .clamp(1, view[0])
    }

    /// 当前开放给一般玩家的范围。
    pub fn view_radius(&self) -> [u8; 2] {
        self.regions.reach().view
    }

    /// 开放给 `player` 的范围。进服回复会告诉客户端，客户端只要范围内的区块。
    pub fn view_of(&self, player: PlayerId) -> [u8; 2] {
        let reach = self.regions.reach();
        reach
            .owner
            .filter(|_| player == OWNER)
            .unwrap_or(reach.view)
    }
}

fn within([h, v]: [u8; 2], max: [u8; 2]) -> [u8; 2] {
    [h.clamp(1, max[0]), v.clamp(1, max[1])]
}
