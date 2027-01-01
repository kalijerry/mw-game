//! 离焦光斑，独立于眩光和镜头后期畸变。

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bokeh {
    /// 0 为直叶片，1 为全圆。
    pub roundness: f32,
    /// -1 柔边，0 均匀，1 亮边。
    pub rim: f32,
    /// 轴向色差，0 到 1。
    pub axial: f32,
}

impl Default for Bokeh {
    fn default() -> Self {
        Self {
            roundness: 0.25,
            rim: 0.,
            axial: 0.,
        }
    }
}

impl Bokeh {
    pub(crate) fn clamped(self) -> Self {
        let finite = |v: f32| if v.is_finite() { v } else { 0. };
        Self {
            roundness: finite(self.roundness).clamp(0., 1.),
            rim: finite(self.rim).clamp(-1., 1.),
            axial: finite(self.axial).clamp(0., 1.),
        }
    }
}
