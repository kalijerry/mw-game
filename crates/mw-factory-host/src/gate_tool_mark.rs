//! 跃迁门工地轨道上吊机与冷源车的画面数据：从哪个方位沿轨道开往哪个方位、走了多久。
//!
//! 单机直接读，联机由服务端算好随 `MWG1` 回给客户端；轨道坐标插值只在这里算，两边画得一样。

use crate::FactoryState;
use mw_mod_endgame_site::{aid_offset, chiller_offset, Side};
use mw_world::{coord, Coord};

/// 工地轨道一圈 16 格（边长 4 格，四个方位各隔 4 格）。
const PERIMETER: f64 = 16.0;
/// 吊机与冷源车对应的立体造型名。
pub const GATE_CRANE_RIG: &str = "gate_crane";
/// 冷源车对应的立体造型名。
pub const GATE_CHILLER_RIG: &str = "gate_chiller";

/// 一台在跃迁门工地轨道上离开原位、前往其他方位作业的吊机或冷源车。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GateToolMark {
    /// 所属跃迁门核心坐标（64 位 `Coord`）。
    pub core: [Coord; 3],
    /// `true` 为冷源车，`false` 为吊机。
    pub chiller: bool,
    /// 工装原来所在的方位。
    pub home: Side,
    /// 工装前往的目标方位。
    pub side: Side,
    /// 沿轨道开到目标方位的总毫秒数。
    pub travel_ms: u32,
    /// 截至查询时刻已走过的毫秒数（`0..=travel_ms`）。
    pub gone_ms: u32,
    /// 是否正在路上开动（断电暂停或已抵达时为 `false`）。
    pub moving: bool,
    /// 是否已抵达目标方位且正在通电作业。
    pub working: bool,
}

impl GateToolMark {
    /// 又过了 `ms` 毫秒：只在路上开动时往前走；刚好到达时切为作业态。
    pub fn after(mut self, ms: u32) -> Self {
        if self.moving {
            self.gone_ms = self.gone_ms.saturating_add(ms).min(self.travel_ms);
            if self.gone_ms >= self.travel_ms {
                self.moving = false;
                self.working = true;
            }
        }
        self
    }

    /// 对应的立体造型名。
    pub fn rig_name(&self) -> &'static str {
        if self.chiller {
            GATE_CHILLER_RIG
        } else {
            GATE_CRANE_RIG
        }
    }

    /// 工装原位方块的整数格坐标。
    pub fn home_pos(&self) -> [Coord; 3] {
        offset_pos(self.core, self.chiller, self.home)
    }

    /// 工装目标方块的整数格坐标。
    pub fn target_pos(&self) -> [Coord; 3] {
        offset_pos(self.core, self.chiller, self.side)
    }

    /// 沿轨道顺时针参数 `perimeter ∈ [0, 16)` 换算为 1×H×1 造型底面西北角坐标。
    ///
    /// 参数 0 对应北吊机 `[0, 0, -2]`，2 为东北角北冷源车 `[2, 0, -2]`，4 为东吊机 `[2, 0, 0]`，依次顺时针。
    pub fn rail_corner(core: [Coord; 3], perimeter: f64) -> [f64; 3] {
        let p = perimeter.rem_euclid(PERIMETER);
        let (dx, dz) = if p <= 2.0 {
            (p, -2.0)
        } else if p <= 6.0 {
            (2.0, p - 4.0)
        } else if p <= 10.0 {
            (8.0 - p, 2.0)
        } else if p <= 14.0 {
            (-2.0, 12.0 - p)
        } else {
            (p - 16.0, -2.0)
        };
        [core[0] as f64 + dx, core[1] as f64, core[2] as f64 + dz]
    }

    /// 此刻造型底面西北角的世界坐标：起步和靠站慢，中间平稳，始终贴合 16 格轨道。
    pub fn place(&self) -> [f64; 3] {
        let start = f64::from(perimeter_of(self.chiller, self.home));
        let delta = match (self.side as i32 - self.home as i32).rem_euclid(4) {
            0 => 0.0,
            1 => 4.0,
            2 => 8.0,
            _ => -4.0,
        };
        let t = if self.travel_ms == 0 {
            1.0
        } else {
            f64::from(self.gone_ms.min(self.travel_ms)) / f64::from(self.travel_ms)
        };
        let ease = t * t * (3.0 - 2.0 * t);
        Self::rail_corner(self.core, start + delta * ease)
    }
}

fn offset_pos(core: [Coord; 3], chiller: bool, side: Side) -> [Coord; 3] {
    let off = if chiller {
        chiller_offset(side)
    } else {
        aid_offset(side)
    };
    [
        core[0] + coord(off[0]),
        core[1] + coord(off[1]),
        core[2] + coord(off[2]),
    ]
}

fn perimeter_of(chiller: bool, side: Side) -> i32 {
    (side as i32) * 4 + if chiller { 2 } else { 0 }
}

impl FactoryState {
    /// 门核心在 `center` 各轴 `radius` 格以内的离位轨道工装。
    pub fn gate_tool_marks(&self, center: [Coord; 3], radius: i32) -> Vec<GateToolMark> {
        let now_ms = self.industry.now_ms();
        let near = |c: [Coord; 3]| (0..3).all(|i| (c[i] - center[i]).abs() <= coord(radius));
        self.warp_gates
            .tool_moves(now_ms)
            .into_iter()
            .filter_map(|m| {
                let core = [m.core.x, m.core.y, m.core.z];
                near(core).then(|| GateToolMark {
                    core,
                    chiller: m.chiller,
                    home: m.home,
                    side: m.side,
                    travel_ms: u32::try_from(m.travel_ms).unwrap_or(u32::MAX),
                    gone_ms: u32::try_from(m.gone_ms).unwrap_or(u32::MAX),
                    moving: m.moving,
                    working: m.working,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(chiller: bool, home: Side, side: Side, travel_ms: u32, gone_ms: u32) -> GateToolMark {
        GateToolMark {
            core: [100, 64, -200],
            chiller,
            home,
            side,
            travel_ms,
            gone_ms,
            moving: gone_ms < travel_ms,
            working: gone_ms >= travel_ms,
        }
    }

    #[test]
    fn endpoints_match_block_offsets_for_every_pair_and_large_coords() {
        let far = [1_i64 << 40, 72, -(1_i64 << 40)];
        for chiller in [false, true] {
            for home in Side::ALL {
                for side in Side::ALL {
                    if home == side {
                        continue;
                    }
                    let mut m = mark(chiller, home, side, 10_000, 0);
                    m.core = far;
                    let start = m.place();
                    let expected_start = m.home_pos().map(|v| v as f64);
                    assert_eq!(start, expected_start, "{chiller} {home:?}->{side:?} start");
                    m.gone_ms = m.travel_ms;
                    let end = m.place();
                    let expected_end = m.target_pos().map(|v| v as f64);
                    assert_eq!(end, expected_end, "{chiller} {home:?}->{side:?} end");
                }
            }
        }
    }

    #[test]
    fn travel_stays_on_rail_takes_shortest_arc_and_moves_smoothly() {
        for (chiller, home, side, travel_ms) in [
            (false, Side::North, Side::East, 10_000),
            (false, Side::North, Side::West, 10_000),
            (false, Side::North, Side::South, 20_000),
            (true, Side::North, Side::East, 10_000),
            (true, Side::East, Side::West, 20_000),
        ] {
            let mut prev = mark(chiller, home, side, travel_ms, 0).place();
            for gone in (50..=travel_ms).step_by(50) {
                let here = mark(chiller, home, side, travel_ms, gone).place();
                let dx = here[0] - 100.0;
                let dz = here[2] + 200.0;
                assert_eq!(here[1], 64.0);
                let ring_dist = dx.abs().max(dz.abs());
                assert!((ring_dist - 2.0).abs() < 1e-9, "偏离轨道: {here:?}");
                let step = (here[0] - prev[0]).hypot(here[2] - prev[2]);
                assert!(step <= 0.1, "单步跳变过大: {step} {home:?}->{side:?}");
                prev = here;
            }
        }
        // 北吊机去西边走逆时针，半程应在 (-2, 64, -2) 而不是经过南边。
        let west_half = mark(false, Side::North, Side::West, 10_000, 5_000).place();
        assert_eq!(west_half, [98.0, 64.0, -202.0]);
    }

    #[test]
    fn after_advances_only_while_moving_and_arrives_into_working_state() {
        let moving = mark(false, Side::North, Side::East, 10_000, 9_800);
        let arrived = moving.after(500);
        assert_eq!(arrived.gone_ms, 10_000);
        assert!(!arrived.moving && arrived.working);
        let paused = GateToolMark {
            moving: false,
            working: false,
            ..mark(true, Side::North, Side::South, 20_000, 4_000)
        };
        assert_eq!(paused.after(1_000), paused);
    }
}
