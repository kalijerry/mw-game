//! 倒影和灯光遮挡在体素网格里步进的参数。各档、各种机器按自己的余量调，不用重新编译着色器。

use crate::caps::Level;
use crate::voxel::pack::Tier;

/// 一条倒影射线走多少步、多远，多粗糙的面才走。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tracing {
    /// 最多走几步；一步是一格、一个 4×4×4 小块或一个空区块。0 表示不走。
    pub steps: u32,
    /// 最远多少格。网格以相机为中心，水平只有 128 格，再远也找不到东西。
    pub reach: f32,
    /// 粗糙度超过它的面不走，0 到 1。
    pub rough: f32,
    /// 粗糙的面每个像素走几条，1 到 8。越多越干净也越慢；镜面只走一条。
    /// 0 表示不映倒影，网格只给灯查遮挡。
    pub rays: u32,
    /// 没有阴影图的灯，每个像素最多给几盏查遮挡，0 到 4。0 时它们只有方块光。
    pub lamps: u32,
}

impl Tracing {
    /// 不走射线。
    pub const OFF: Self = Self {
        steps: 0,
        reach: 0.,
        rough: 0.,
        rays: 1,
        lamps: 0,
    };

    /// 倒影和灯光遮挡各按自己的级别合成一份。高和最高取现成两档的值，
    /// 低和中只缩短距离、收紧粗糙度上限、少走射线；灯光遮挡只改盏数。
    pub(crate) fn composed(reflection: Level, lamps: Level) -> Self {
        let high = Tier::High.detail().tracing;
        let top = Tier::Top.detail().tracing;
        let lamp_count = match lamps {
            Level::Off => 0,
            Level::Low => 1,
            Level::Medium | Level::High => high.lamps,
            Level::Top | Level::Cinema => top.lamps,
        };
        let mirror = match reflection {
            Level::Off if lamp_count == 0 => return Self::OFF,
            // 只查灯影：步数沿用灯影所在的那一档。
            Level::Off => Self {
                rays: 0,
                ..if matches!(lamps, Level::Top | Level::Cinema) {
                    top
                } else {
                    high
                }
            },
            Level::Low => Self {
                reach: 48.,
                rough: 0.3,
                ..high
            },
            Level::Medium => Self {
                reach: 80.,
                rough: 0.45,
                ..high
            },
            Level::High => high,
            Level::Top | Level::Cinema => top,
        };
        Self {
            lamps: lamp_count,
            ..mirror
        }
    }

    /// 映不映倒影。
    pub(crate) fn reflects(self) -> bool {
        self.steps > 0 && self.rays > 0
    }

    /// [`Self::packed`] 的字节数。
    pub(crate) const BYTES: u64 = 32;

    /// 着色器里 `tracing` 的内容。`turn` 是这一帧用第几组方向；
    /// 没有时域累积（玩家关了超分）时为 `None`，方向固定不变，相邻 2×2 个像素分着走、合起来平均，
    /// 所以射线不用加。映不映得出东西不变。
    pub(crate) fn packed(self, turn: Option<u32>, stable_reflection: bool) -> [f32; 8] {
        [
            self.steps as f32,
            self.reach,
            self.rough,
            turn.unwrap_or(0) as f32,
            self.rays.min(8) as f32,
            self.lamps.min(4) as f32,
            f32::from(turn.is_some() && stable_reflection),
            0.,
        ]
    }
}

impl Default for Tracing {
    fn default() -> Self {
        Self {
            steps: 96,
            reach: 112.,
            rough: 0.6,
            rays: 2,
            lamps: 3,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rough_faces_reflect_without_history_too() {
        let usual = Tracing::default();
        let [with, without] = [Some(3), None].map(|turn| usual.packed(turn, false));
        // 步数、距离、最粗糙到多少和射线数都不随超分开关变。
        assert_eq!(with[..3], without[..3]);
        assert_eq!(with[4], without[4]);
        assert_eq!((with[3], without[3]), (3., 0.));
        assert_eq!(Tracing::OFF.packed(None, false)[0], 0.);
    }

    #[test]
    fn presets_compose_to_the_tier_values_and_items_stay_apart() {
        for tier in [
            Tier::Baseline,
            Tier::Low,
            Tier::Medium,
            Tier::High,
            Tier::Top,
        ] {
            let request = crate::caps::Request::preset(tier);
            let [mirror, lamps] = [
                crate::caps::Item::VoxelReflection,
                crate::caps::Item::LampShadows,
            ]
            .map(|item| request.level(item));
            // 基础档不走分层画法，细致程度没人读。
            if tier != Tier::Baseline {
                assert_eq!(Tracing::composed(mirror, lamps), tier.detail().tracing);
            }
        }
        for level in Level::ALL {
            let lamps_only = Tracing::composed(Level::Off, level);
            assert!(!lamps_only.reflects());
            assert_eq!(lamps_only.steps > 0, level.on());
            let mirror_only = Tracing::composed(level, Level::Off);
            assert_eq!(mirror_only.lamps, 0);
            assert_eq!(mirror_only.reflects(), level.on());
        }
        assert_eq!(
            Tracing::composed(Level::Off, Level::Top).packed(None, false)[4],
            0.
        );
    }

    #[test]
    fn only_temporal_frames_can_schedule_fewer_reflection_samples() {
        let tracing = Tracing::default();
        assert_eq!(tracing.packed(None, true), tracing.packed(None, false));
        let mut expected = tracing.packed(Some(1), false);
        assert_eq!(expected[6..], [0., 0.]);
        expected[6] = 1.;
        assert_eq!(tracing.packed(Some(1), true), expected);
        assert_eq!(std::mem::size_of_val(&expected) as u64, Tracing::BYTES);
    }
}
