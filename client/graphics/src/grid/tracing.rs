//! 倒影和灯光遮挡在体素网格里步进的参数。各档、各种机器按自己的余量调，不用重新编译着色器。

/// 没有时域累积时，粗糙的面每个像素多走几倍的射线：不能靠前后帧平均，颗粒要在这一帧里压下去。
const ALONE: u32 = 2;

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
    /// 没有时域累积（玩家关了超分）时为 `None`，方向固定不变，粗糙的面多走几条。映不映得出东西不变。
    pub(crate) fn packed(self, turn: Option<u32>) -> [f32; 8] {
        let rays = match turn {
            Some(_) => self.rays,
            None => self.rays.saturating_mul(ALONE),
        };
        [
            self.steps as f32,
            self.reach,
            self.rough,
            turn.unwrap_or(0) as f32,
            rays.clamp(1, 8) as f32,
            self.lamps.min(4) as f32,
            0.,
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
        let [with, without] = [Some(3), None].map(|turn| usual.packed(turn));
        // 步数、距离和最粗糙到多少都不随超分开关变。
        assert_eq!(with[..3], without[..3]);
        assert_eq!((with[3], without[3]), (3., 0.));
        assert!(without[4] > with[4]);
        assert_eq!(Tracing::OFF.packed(None)[0], 0.);
    }
}
