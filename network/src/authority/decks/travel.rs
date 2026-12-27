//! 载具的里程和运货记账：上报 `vehicle:travel_land`、`vehicle:travel_water`、`vehicle:travel_air`
//! （走过的格数）和 `vehicle:hauled`（经对接口运到地面站台的件数）两类任务计数。单机与联机同走这里。
//!
//! 里程按 [`CELL`] 格见方的格子记：驾驶员踩着油门或升降、进了一个最近没到过的格子才算，原地打转、
//! 前后蹭、被撞着走都不算；一步跳得太远按传送处理。运货只算从地面站台装车、开出 [`HAUL`] 格以外
//! 卸到地面站台的；送到过某处的货再从那一带装走不再计数，所以来回倒同一批刷不出件数。
//! 账只在内存里，重开服务器后从零记起。

use mw_coord::Coord;
use mw_session::PlayerId;
use mw_space_store::SpaceKey;
use std::collections::{BTreeMap, VecDeque};

/// 里程格子的边长，也是一次上报的格数。
pub(in crate::authority) const CELL: u32 = 32;
/// 装货处和卸货处至少隔这么远。
pub(in crate::authority) const HAUL: f64 = 128.0;
/// 最近到过的格子记这么多个。
const RECENT: usize = 8;
/// 两次看之间移动超过这么多格按传送处理。
const JUMP: f64 = 200.0;
/// 认“同一带”的边长。
const AREA: Coord = 64;

#[derive(Default)]
struct Trip {
    at: [f64; 3],
    recent: VecDeque<[Coord; 2]>,
    driver: Option<PlayerId>,
    /// 车上还没卸的地面来货：（物品，件数，装货处）。
    loads: Vec<(u32, u32, [Coord; 3])>,
}

/// 一个维度里全部载具的账。
#[derive(Default)]
pub(in crate::authority) struct Log {
    trips: BTreeMap<SpaceKey, Trip>,
    /// 靠载具送到某一带、还没从那里装走过的货。
    delivered: BTreeMap<([Coord; 2], u32), u32>,
}

fn cell(at: [f64; 3], side: f64) -> [Coord; 2] {
    [at[0], at[2]].map(|v| (v / side).floor() as Coord)
}

fn area(p: [Coord; 3]) -> [Coord; 2] {
    [p[0].div_euclid(AREA), p[2].div_euclid(AREA)]
}

impl Log {
    /// 看一眼 `key` 这辆现在在哪。`driving` 是正在给油或升降的驾驶员。
    /// 返回这一步该记给谁一格里程。
    pub(in crate::authority) fn moved(
        &mut self,
        key: SpaceKey,
        at: [f64; 3],
        driving: Option<PlayerId>,
    ) -> Option<PlayerId> {
        let here = cell(at, f64::from(CELL));
        let fresh = !self.trips.contains_key(&key);
        let trip = self.trips.entry(key).or_default();
        let jumped = fresh || (at[0] - trip.at[0]).hypot(at[2] - trip.at[2]) > JUMP;
        trip.at = at;
        trip.driver = driving.or(trip.driver);
        if jumped {
            trip.recent = VecDeque::from([here]);
            return None;
        }
        if trip.recent.contains(&here) {
            return None;
        }
        trip.recent.push_back(here);
        if trip.recent.len() > RECENT {
            trip.recent.pop_front();
        }
        driving
    }

    /// 地面站台 `from` 往 `key` 上装了 `count` 件。
    pub(in crate::authority) fn load(
        &mut self,
        key: SpaceKey,
        item: u32,
        count: u32,
        from: [Coord; 3],
    ) {
        // 早先运到这一带的货又装走，不是新货。
        let back = self.delivered.entry((area(from), item)).or_default();
        let returned = count.min(*back);
        *back -= returned;
        if count > returned {
            let trip = self.trips.entry(key).or_default();
            trip.loads.push((item, count - returned, from));
        }
    }

    /// `key` 往地面站台 `to` 卸了 `count` 件，返回记多少件、记给谁。
    pub(in crate::authority) fn unload(
        &mut self,
        key: SpaceKey,
        item: u32,
        count: u32,
        to: [Coord; 3],
    ) -> Option<(PlayerId, u32)> {
        let trip = self.trips.get_mut(&key)?;
        let (mut left, mut hauled, mut used) = (count, 0, 0);
        for load in trip.loads.iter_mut().filter(|l| l.0 == item) {
            let n = load.1.min(left);
            load.1 -= n;
            left -= n;
            used += n;
            let far = |i: usize| (load.2[i] - to[i]) as f64;
            if far(0).hypot(far(2)) >= HAUL {
                hauled += n;
            }
        }
        trip.loads.retain(|l| l.1 > 0);
        *self.delivered.entry((area(to), item)).or_default() += used;
        trip.driver.filter(|_| hauled > 0).map(|p| (p, hauled))
    }

    /// 只留还在的载具。
    pub(in crate::authority) fn keep(&mut self, alive: impl Fn(SpaceKey) -> bool) {
        self.trips.retain(|k, _| alive(*k));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: SpaceKey = SpaceKey(1);
    const WHO: PlayerId = PlayerId(7);

    /// 手算：沿 x 开到 320 格，跨过 10 条 32 格的边界，记 10 格里程。
    #[test]
    fn only_new_ground_under_power_counts() {
        let mut log = Log::default();
        let mut drive = |x: f64, who| log.moved(KEY, [x, 0.0, 0.0], who).is_some();
        let straight = (0..=20).filter(|i| drive(f64::from(*i) * 16.0, Some(WHO)));
        assert_eq!(straight.count(), 10);
        // 来回蹭、松着油门滑、传送都不记。
        assert!(!drive(290.0, Some(WHO)) && !drive(320.0, Some(WHO)));
        assert!(!drive(360.0, None));
        assert!(!drive(5000.0, Some(WHO)));
    }

    #[test]
    fn goods_count_once_after_a_real_trip() {
        let (a, b) = ([0, 0, 0], [200, 0, 0]);
        let mut log = Log::default();
        log.moved(KEY, [0.0; 3], Some(WHO));
        log.load(KEY, 3, 16, a);
        // 原地卸回去不算。
        assert_eq!(log.unload(KEY, 3, 16, a), None);
        log.load(KEY, 3, 16, a);
        assert_eq!(log.unload(KEY, 3, 16, b), None, "这批是刚退回来的");
        log.load(KEY, 3, 40, a);
        assert_eq!(log.unload(KEY, 3, 40, b), Some((WHO, 40)));
        // 从 b 装回刚送到的货开回 a：不记。
        log.load(KEY, 3, 40, b);
        assert_eq!(log.unload(KEY, 3, 40, a), None);
    }
}
