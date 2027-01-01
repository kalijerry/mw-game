//! 轻量画法的光色在处理器上再算一份，交给远景通道，远处的山和海才和近处一个颜色。
//! 公式和数值与 `shaders/lite/light.wgsl` 相同，测试按着色器里的写法核对。
use super::{Globals, VoxelRenderer};
use crate::effect::PlainLight;
use glam::Vec3;

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// 露天、没有遮挡的地方的光色。`thicker` 是浓一些的雾。
fn plain(g: &Globals, thicker: bool) -> PlainLight {
    let rgb = |v: [f32; 4]| Vec3::new(v[0], v[1], v[2]);
    let (height, day, dusk, grey) = (g.sun[1], g.sun[3], g.zenith[3], g.shadow[3]);
    let through = 1. - 0.92 * grey;
    let low = dusk.max(1. - smooth(0.06, 0.36, height));
    let colour = Vec3::new(0.74, 0.65, 0.51).lerp(Vec3::new(1.25, 0.64, 0.20), low);
    let sun = colour * smooth(0.05, 0.16, height) * day * through;
    let above = rgb(g.horizon).lerp(rgb(g.zenith), 0.6);
    let open = (above * above * 0.6 + Vec3::new(0.085, 0.083, 0.082))
        .lerp(Vec3::new(0.11, 0.075, 0.05), dusk * 0.55)
        + Vec3::new(0.045, 0.042, 0.038) * grey;
    let bounce = Vec3::new(0.20, 0.165, 0.115) * smooth(0.05, 0.4, height) * through;
    let night = Vec3::new(0.028, 0.050, 0.112);
    let facing = |side: f32| (open * side + bounce * (1. - side)) * day + night * side;
    PlainLight {
        sun,
        up: facing(1.),
        side: facing(0.66),
        sky: [rgb(g.zenith), rgb(g.horizon)],
        haze: 0.20 + 0.16 * dusk + 0.22 * grey + if thicker { 0.12 } else { 0. },
    }
}

impl VoxelRenderer {
    /// 正在用轻量画法时，这一帧的光色。
    pub(crate) fn plain_light(&self) -> Option<PlainLight> {
        self.caps()
            .lite
            .then(|| plain(&self.globals_now, self.improved_fog()))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_numbers_are_those_of_the_shader() {
        let shader = include_str!("shaders/lite/light.wgsl");
        for number in [
            "vec3(0.74, 0.65, 0.51), vec3(1.25, 0.64, 0.20)",
            "smoothstep(0.06, 0.36, g.sun.y)",
            "above * 0.6 + vec3(0.085, 0.083, 0.082)",
            "vec3(0.11, 0.075, 0.05)",
            "vec3(0.045, 0.042, 0.038) * g.shadow.w",
            "vec3(0.20, 0.165, 0.115) * (1. - side) * smoothstep(0.05, 0.4, g.sun.y)",
            "vec3(0.028, 0.050, 0.112)",
            "0.20 + 0.16 * g.zenith.w + 0.22 * g.shadow.w + select(0., 0.12, improved)",
        ] {
            assert!(shader.contains(number), "两边的数值对不上：{number}");
        }
    }
}
