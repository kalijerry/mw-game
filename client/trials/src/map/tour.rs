//! 大地图里的传送：站上传送台停一会儿就出发。只算该不该走、发哪些指令，画面由客户端装。

use super::{layout::stations, pads, FOOT, MAP_ID};
use crate::{find, Trial};
use std::collections::HashSet;
use std::time::Duration;

/// 在台上站够这么久才出发，路过不算。
const DWELL: Duration = Duration::from_millis(1000);
/// 脚离台中心水平、竖直各多少格内算站在台上。
const REACH: (f64, f64) = (0.8, 1.2);
/// 多少格以内的传送台挂牌子。
const SIGHT: f64 = 64.0;
/// 牌子离台面多高。低于眼睛，站着往远处看时各排的牌子才错得开。
const SIGN_HEIGHT: f64 = 0.9;

struct Pad {
    /// 去哪；回大厅的台是 [`MAP_ID`]。
    to: &'static str,
    feet: [f64; 3],
    /// 踩上去是把这一区重来一遍，而不是过去。
    again: bool,
}

/// 一个传送台上方该挂的牌子。
pub struct Sign {
    /// 牌子中心。
    pub at: [f64; 3],
    /// 通往哪个场景；回大厅时是大地图本身。
    pub to: &'static Trial,
    /// 踩上去是把这一区重来一遍。
    pub again: bool,
}

/// 这一帧的结果。
pub enum Step {
    /// 不在任何传送台上。
    Away,
    /// 站在通往某场景的台上，还没出发。回大厅时场景是大地图本身。
    Waiting(&'static Trial),
    /// 站在某场景的重来台上，还没重来。
    Resetting(&'static Trial),
    /// 现在出发。
    Go(Trip),
}

/// 一次出发要做的事。
pub struct Trip {
    /// 目的地；回大厅时是大地图本身。
    pub to: &'static Trial,
    /// 到场要发给服务端的指令，照场景装朝向和模式。
    pub commands: Vec<String>,
    /// 这一区还没搭过，要先 [`super::raise`] 再发指令。搭失败了用 [`Tour::forget`] 让下次重搭。
    pub raise: bool,
}

/// 一次进大地图期间的传送状态。
pub struct Tour {
    pads: Vec<Pad>,
    /// 离开过所有传送台之后才认下一次，免得刚到就又被送走。
    armed: bool,
    stood: Duration,
    /// 领过进场物品的场景。
    visited: HashSet<&'static str>,
}

impl Default for Tour {
    fn default() -> Self {
        Self::new()
    }
}

impl Tour {
    /// 玩家刚进大厅时的状态。
    pub fn new() -> Self {
        let ground = mw_worldgen::FLAT_SURFACE as f64 + 1.0 + FOOT;
        let hub = pads().map(|(s, [x, z], _)| Pad {
            to: s.trial().id,
            feet: [f64::from(x) + 0.5, ground, f64::from(z) + 0.5],
            again: false,
        });
        let home = stations().filter_map(|s| {
            let feet = s.arrival()?;
            Some(Pad {
                to: MAP_ID,
                feet,
                again: false,
            })
        });
        let again = stations().filter_map(|s| {
            let [x, y, z] = s.reset_pad()?;
            Some(Pad {
                to: s.trial().id,
                feet: [x, y + FOOT, z],
                again: true,
            })
        });
        Self {
            pads: hub.chain(home).chain(again).collect(),
            armed: false,
            stood: Duration::ZERO,
            visited: HashSet::new(),
        }
    }

    /// 每帧一次：`feet` 是玩家脚的位置，`dt` 是这一帧多长。
    pub fn step(&mut self, feet: [f64; 3], dt: Duration) -> Step {
        let on = self.pads.iter().find(|p| {
            (p.feet[0] - feet[0]).abs() <= REACH.0
                && (p.feet[2] - feet[2]).abs() <= REACH.0
                && (p.feet[1] - feet[1]).abs() <= REACH.1
        });
        let again = on.is_some_and(|p| p.again);
        let Some(trial) = on.and_then(|p| find(p.to)) else {
            (self.armed, self.stood) = (true, Duration::ZERO);
            return Step::Away;
        };
        if !self.armed {
            return Step::Away;
        }
        self.stood += dt;
        if self.stood < DWELL {
            return if again {
                Step::Resetting(trial)
            } else {
                Step::Waiting(trial)
            };
        }
        (self.armed, self.stood) = (false, Duration::ZERO);
        if !again {
            return Step::Go(self.trip(trial));
        }
        self.forget(trial.id);
        let mut trip = self.trip(trial);
        // 进场物品重新发一份，先清掉上一局剩下的。
        trip.commands.insert(0, "/clear".into());
        Step::Go(trip)
    }

    /// `eye` 附近各传送台的牌子，画面由客户端装。
    pub fn signs(&self, eye: [f64; 3]) -> impl Iterator<Item = Sign> + '_ {
        self.pads.iter().filter_map(move |p| {
            let [x, y, z] = p.feet;
            let at = [x, y + SIGN_HEIGHT, z];
            let far: f64 = (0..3).map(|i| (at[i] - eye[i]).powi(2)).sum();
            (far <= SIGHT * SIGHT).then(|| find(p.to))?.map(|to| Sign {
                at,
                to,
                again: p.again,
            })
        })
    }

    /// 撤掉到过 `id` 的记录：下次过去重新搭、重新发物品。
    pub fn forget(&mut self, id: &str) {
        self.visited.remove(id);
    }

    fn trip(&mut self, to: &'static Trial) -> Trip {
        let first = to.id != MAP_ID && self.visited.insert(to.id);
        let offset = stations()
            .find(|s| s.trial().id == to.id)
            .map_or([0, 0], |s| s.offset);
        Trip {
            to,
            commands: to.commands_at(offset, first),
            raise: first,
        }
    }
}
