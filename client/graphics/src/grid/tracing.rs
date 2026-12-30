//! 倒影和灯光遮挡在体素网格里步进的参数。各档、各种机器按自己的余量调，不用重新编译着色器。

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
            self.rays.clamp(1, 8) as f32,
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
