//! 火箭和转运车的画面数据：谁在动、从哪到哪、走了多久。
//!
//! 单机直接读，联机由服务端算好随 `MWG1` 回给客户端；路线、升空和落回的高度只在这里算，
//! 两边画得一样。

use mw_mod_launch::{Phase, SiteView, CLIMB_MS, LAND_MS, TICK_MS};
use mw_world::{body::turned, coord, BlockPos, Coord};

use crate::FactoryState;

/// 发射台、转运坞的中心离主格多远：两者都是正面朝北时往南数。
const PAD_MIDDLE: i32 = 7;
const DOCK_MIDDLE: i32 = 8;
/// 火箭底离发射台、转运车底离地多高。转运车的台面正好和发射台的支座齐平。
pub const ROCKET_BASE: f64 = 4.;
/// 升空的加速度，格每二次方秒：先慢后快，末了约 600 格高。
const CLIMB: f64 = 0.75;
/// 助推级落地前的减速，格每二次方秒：从约 470 格高下来，挨地时正好停住。
const BRAKE: f64 = 1.5;

/// 在做什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RocketAct {
    /// 转运车：载着火箭从坞开到台上。
    Haul,
    /// 转运车：空车，从台上开回坞里；走完就停在坞里。
    Home,
    /// 立在台上。
    Stand,
    /// 立在台上，正在倒计时。
    Count,
    /// 点火升空。
    Climb,
    /// 助推级落回来。
    Land,
}

impl RocketAct {
    /// 全部动作，联机按序号传。
    pub const ALL: [RocketAct; 6] = [
        RocketAct::Haul,
        RocketAct::Home,
        RocketAct::Stand,
        RocketAct::Count,
        RocketAct::Climb,
        RocketAct::Land,
    ];
}

/// 一枚火箭或一辆转运车。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RocketMark {
    /// 在做什么。
    pub act: RocketAct,
    /// 火箭型号的序号；空车时没有意义。
    pub kind: u8,
    /// 转运坞中心那一格；没有坞时和 `pad` 相同。
    pub dock: [Coord; 3],
    /// 发射台中心那一格。
    pub pad: [Coord; 3],
    /// 全程多少毫秒；不动的为 0。
    pub total_ms: u32,
    /// 走了多少毫秒。
    pub gone_ms: u32,
    /// 是不是在走；转运车停在半路时不走。
    pub moving: bool,
}

fn middle(at: BlockPos, turn: u8, out: i32) -> [Coord; 3] {
    let p = at.offset(turned([0, 0, out], turn));
    [p.x, p.y, p.z]
}

impl RocketMark {
    /// 又过了 `ms` 毫秒：在走的往前走，最多到头。
    pub fn after(mut self, ms: u32) -> Self {
        if self.moving {
            self.gone_ms = self.gone_ms.saturating_add(ms).min(self.total_ms);
        }
        self
    }

    fn seconds(&self) -> f64 {
        f64::from(self.gone_ms.min(self.total_ms)) / 1000.
    }

    /// 走完了几成。
    fn done(&self) -> f64 {
        if self.total_ms == 0 {
            1.
        } else {
            f64::from(self.gone_ms.min(self.total_ms)) / f64::from(self.total_ms)
        }
    }

    /// 底面中心在哪。转运车贴着地走，火箭在它的台面上。
    pub fn place(&self) -> [f64; 3] {
        let mid = |p: [Coord; 3]| [p[0] as f64 + 0.5, p[1] as f64, p[2] as f64 + 0.5];
        let (dock, pad) = (mid(self.dock), mid(self.pad));
        let on_road = |t: f64| [0, 1, 2].map(|i| dock[i] + (pad[i] - dock[i]) * t);
        let above = |h: f64| [pad[0], pad[1] + ROCKET_BASE + h, pad[2]];
        match self.act {
            RocketAct::Haul => on_road(self.done()),
            RocketAct::Home => on_road(1. - self.done()),
            RocketAct::Stand | RocketAct::Count => above(0.),
            RocketAct::Climb => above(CLIMB / 2. * self.seconds().powi(2)),
            RocketAct::Land => {
                let left = f64::from(self.total_ms) / 1000. - self.seconds();
                above(BRAKE / 2. * left.powi(2))
            }
        }
    }

    /// 转运车车头在水平面上的方向，长度为 1；去程回程一样，不用掉头。
    pub fn heading(&self) -> [f64; 2] {
        let along = [0, 2].map(|i| (self.pad[i] - self.dock[i]) as f64);
        let long = along[0].hypot(along[1]);
        if long < 1e-6 {
            [1., 0.]
        } else {
            along.map(|v| v / long)
        }
    }
}

fn ms(ticks: u64) -> u32 {
    u32::try_from(ticks.saturating_mul(TICK_MS)).unwrap_or(u32::MAX)
}

/// 一座发射场要画的：转运车、台上的火箭、升空的和落回来的。
fn marks_of(view: &SiteView) -> Vec<RocketMark> {
    let pad = middle(view.pad, view.turn, PAD_MIDDLE);
    let dock = view.dock.map(|(at, turn)| middle(at, turn, DOCK_MIDDLE));
    let still = |act, kind| RocketMark {
        act,
        kind,
        dock: dock.unwrap_or(pad),
        pad,
        total_ms: 0,
        gone_ms: 0,
        moving: false,
    };
    let run = |act, kind, total: u32, left: u32, moving| RocketMark {
        total_ms: total,
        gone_ms: total.saturating_sub(left),
        moving,
        ..still(act, kind)
    };
    let state = &view.state;
    let mut out = Vec::new();
    match state.phase {
        Phase::Empty => {}
        Phase::Roll { kind, left } => {
            let road = state.road.unwrap_or(left).max(left);
            let moving = state.road.is_some();
            out.push(run(RocketAct::Haul, kind, ms(road), ms(left), moving));
        }
        Phase::Fuel { kind, .. } => out.push(still(RocketAct::Stand, kind)),
        Phase::Count { kind, .. } => out.push(still(RocketAct::Count, kind)),
        Phase::Climb { kind, left } => {
            let total = CLIMB_MS as u32;
            out.push(run(RocketAct::Climb, kind, total, ms(left), true));
        }
    }
    if let (Some(road), false) = (state.road, matches!(state.phase, Phase::Roll { .. })) {
        let (total, left) = (ms(road.max(state.back)), ms(state.back));
        out.push(run(RocketAct::Home, 0, total, left, state.back > 0));
    }
    for f in state.flights.iter().filter(|f| f.booster) {
        let (total, left) = (LAND_MS as u32, ms(f.left));
        if left <= total {
            out.push(run(RocketAct::Land, f.kind, total, left, true));
        }
    }
    out
}

impl FactoryState {
    /// 发射台在 `center` 水平 `radius` 格以内的火箭和转运车。
    pub fn rocket_marks(&self, center: [Coord; 3], radius: i32) -> Vec<RocketMark> {
        let near = |v: &SiteView| {
            let off = |a: Coord, b: Coord| (a - b).abs() <= coord(radius);
            off(v.pad.x, center[0]) && off(v.pad.z, center[2])
        };
        let views = self.launch.views().filter(near);
        views.flat_map(|v| marks_of(&v)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAD: [Coord; 3] = [100, 64, 0];

    fn mark(act: RocketAct, total_ms: u32, gone_ms: u32) -> RocketMark {
        RocketMark {
            act,
            kind: 0,
            dock: [0, 60, 0],
            pad: PAD,
            total_ms,
            gone_ms,
            moving: true,
        }
    }

    #[test]
    fn the_crawler_goes_out_and_back_along_one_line() {
        assert_eq!(mark(RocketAct::Haul, 1000, 0).place(), [0.5, 60., 0.5]);
        let half = [50.5, 62., 0.5];
        assert_eq!(mark(RocketAct::Haul, 1000, 0).after(500).place(), half);
        assert_eq!(mark(RocketAct::Home, 1000, 500).place(), half);
        let home = mark(RocketAct::Home, 1000, 900).after(5_000);
        assert_eq!(home.place(), [0.5, 60., 0.5]);
        assert_eq!(home.heading(), [1., 0.]);
    }

    #[test]
    fn a_rocket_leaves_the_mount_slowly_and_a_booster_touches_down_at_rest() {
        let up = |gone| mark(RocketAct::Climb, 40_000, gone).place()[1] - 68.;
        assert_eq!(up(0), 0.);
        assert!(up(2_000) < 2. && up(40_000) > 500.);
        let down = |gone| mark(RocketAct::Land, 25_000, gone).place()[1] - 68.;
        assert!(down(0) > 400. && down(24_000) < 1.);
        assert_eq!(down(25_000), 0.);
    }
}
