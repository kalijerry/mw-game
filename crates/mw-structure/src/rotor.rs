//! 巨构成形后会转的部分。
//!
//! 它们不在蓝图里，玩家不用搭；成形时由宿主按这里的数据建出来，拆散时消失。每座巨构一份
//! [`Turning`]，格子数据由生成蓝图的脚本一起写出，挡在转动路上的静止方块也在那里让开。
//! 数据是 [`mw_world::boxlist`] 的长方体清单，组名是转动部分的名称，以转动中心为原点，原点在格角上。

use mw_world::{boxlist, BlockId, BlockRegistry};

/// 一个会转的部分。朝向都按控制器朝默认方向时算，随整机一起转。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rotor {
    /// 名称，也是数据里的组名。
    pub id: &'static str,
    /// 挂在同一座巨构的第几个部分上，跟着它转；必须排在自己前面。`None` 直接挂在整机上。
    pub parent: Option<usize>,
    /// 先绕 `tilt_axis` 歪多少度，再绕自己的轴转。
    pub tilt_degrees: f64,
    /// 歪向哪边。
    pub tilt_axis: [f64; 3],
    /// 自己格子里的转轴。
    pub axis: [f64; 3],
    /// 多少秒转一圈，负数反着转。暂定值，没有请玩家试过。
    pub lap_seconds: f64,
}

/// 一座巨构全部会转的部分。
#[derive(Debug)]
pub struct Turning {
    /// 哪张蓝图的。
    pub blueprint: &'static str,
    /// 转动中心所在的格子相对控制器的偏移（控制器朝默认方向时）。
    pub center: [i32; 3],
    /// 最大的一个部分直径多少格，换远近档用。
    pub size: f32,
    /// 各部分，次序固定。
    pub rotors: &'static [Rotor],
    pub(crate) data: &'static str,
    pub(crate) block: fn(&str) -> Option<&'static str>,
}

impl Turning {
    /// 一个部分的全部方块。方块表缺任何一种时返回 `None`。
    #[must_use]
    pub fn cells(
        &self,
        rotor: &Rotor,
        registry: &dyn BlockRegistry,
    ) -> Option<Vec<([i32; 3], BlockId)>> {
        boxlist::parse(self.data)
            .ok()?
            .into_iter()
            .filter(|cell| cell.group == rotor.id)
            .map(|cell| Some((cell.at, registry.lookup((self.block)(cell.key)?)?)))
            .collect()
    }
}

/// 全部有会转部分的巨构。
pub const TURNINGS: [&Turning; 2] = [
    &crate::star_forge_rotors::STAR_FORGE_TURNING,
    &crate::gyro_forge_blueprint::GYRO_FORGE_TURNING,
];

#[cfg(test)]
mod tests {
    use super::*;

    /// 每个部分离转动中心最近和最远多少格，按方块的角算。
    fn shell(turning: &Turning, rotor: &Rotor) -> (f64, f64) {
        let cells = boxlist::parse(turning.data).unwrap();
        let own = cells.iter().filter(|c| c.group == rotor.id);
        let corners = own.flat_map(|c| {
            (0..8)
                .map(move |k| [k & 1, k >> 1 & 1, k >> 2].map(f64::from))
                .map(move |k| {
                    (0..3)
                        .map(|i| (f64::from(c.at[i]) + k[i]).powi(2))
                        .sum::<f64>()
                        .sqrt()
                })
        });
        corners.fold((f64::MAX, 0.0), |(near, far), d| (near.min(d), far.max(d)))
    }

    /// 转起来时各部分占据离中心不同远近的球壳，互相碰不到。
    #[test]
    fn rotors_never_reach_each_other() {
        for turning in TURNINGS {
            let mut shells: Vec<_> = turning.rotors.iter().map(|r| shell(turning, r)).collect();
            shells.sort_by(|a, b| a.0.total_cmp(&b.0));
            assert!(shells.iter().all(|(near, far)| near < far), "{shells:?}");
            assert!(shells.windows(2).all(|w| w[0].1 < w[1].0), "{shells:?}");
            let wide = shells.last().unwrap().1 * 2.0;
            assert!((wide - f64::from(turning.size)).abs() < 6.0, "{wide}");
        }
    }

    #[test]
    fn every_cell_belongs_to_a_known_rotor_and_block() {
        for turning in TURNINGS {
            for cell in boxlist::parse(turning.data).unwrap() {
                assert!(
                    turning.rotors.iter().any(|r| r.id == cell.group),
                    "{cell:?}"
                );
                assert!((turning.block)(cell.key).is_some(), "{cell:?}");
            }
        }
    }

    #[test]
    fn a_rotor_only_hangs_on_an_earlier_one() {
        for turning in TURNINGS {
            for (i, rotor) in turning.rotors.iter().enumerate() {
                assert!(rotor.parent.is_none_or(|p| p < i), "{}", rotor.id);
            }
        }
    }
}
