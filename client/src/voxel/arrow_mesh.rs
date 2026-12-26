//! 箭的造型：箭杆、箭镞和尾羽，沿飞行方向摆。俯仰由插值时算出的前倾角给。

use crate::voxel::drops::push_box;
use crate::voxel::mesh::MeshPart;

/// 在飞的箭在生物台账里的种类名，和 `mw-mod-combat` 一致。
pub const ARROW_KIND: &str = "base:shot_arrow";
/// 箭尾到箭镞根部的距离，供弓弩定位。
pub(crate) const SHAFT: f32 = 0.62;
/// 从箭头尖到箭尾的长度（米）。
pub const ARROW_LENGTH: f32 = SHAFT + 0.064;

/// 手持、搭弦、掉落和飞行共用。每项是距箭尾的中心距离、完整尺寸和贴图。
pub(crate) fn arrow_parts([wood, head, feather]: [u16; 3]) -> [(f32, [f32; 3], u16); 5] {
    [
        (SHAFT / 2., [0.018, 0.018, SHAFT], wood),
        (SHAFT + 0.014, [0.022, 0.066, 0.04], head),
        (SHAFT + 0.048, [0.018, 0.032, 0.032], head),
        (0.085, [0.006, 0.075, 0.11], feather),
        (0.085, [0.075, 0.006, 0.11], feather),
    ]
}

/// 速度对应的前倾角：往下飞为正。和 `Tip::lean` 同一个方向。
pub(crate) fn lean_of(vel_mm_s: [i32; 3]) -> f32 {
    let [x, y, z] = vel_mm_s.map(|v| v as f32);
    let flat = x.hypot(z);
    if flat == 0.0 && y == 0.0 {
        return 0.0;
    }
    (-y).atan2(flat)
}

/// `tip` 是箭头尖的位置，箭身朝 `yaw` 的反方向伸出去。`tiles` 依次是箭杆、箭镞、尾羽。
pub(super) fn push_arrow(
    out: &mut MeshPart,
    tip: [f32; 3],
    yaw: f32,
    tiles: [u16; 3],
    light: [u8; 2],
) {
    let (s, c) = yaw.sin_cos();
    for (offset, size, tile) in arrow_parts(tiles) {
        let d = ARROW_LENGTH - offset;
        let centre = [tip[0] - s * d, tip[1], tip[2] - c * d];
        push_box(out, centre, size.map(|v| v / 2.), yaw, [tile; 6], light);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lean_follows_the_path() {
        assert_eq!(lean_of([0; 3]), 0.0);
        assert_eq!(lean_of([10, 0, 0]), 0.0);
        assert!(lean_of([10, -10, 0]) > 0.7);
        assert!(lean_of([0, 10, 10]) < -0.7);
    }

    #[test]
    fn turning_the_arrow_keeps_the_point_fixed_and_both_head_sections() {
        let mut out = MeshPart::default();
        push_arrow(
            &mut out,
            [0.; 3],
            std::f32::consts::FRAC_PI_2,
            [1, 2, 3],
            [0, 255],
        );
        let head: Vec<_> = out.vertices.iter().filter(|v| v.tile == 2).collect();
        assert_eq!(head.len(), 2 * 6 * 4);
        assert!(head.iter().all(|v| v.pos[0] <= 1e-5));
        assert!(head.iter().any(|v| v.pos[0].abs() < 1e-5));
        assert!(out
            .vertices
            .iter()
            .any(|v| (v.pos[0] + ARROW_LENGTH).abs() < 1e-5));
    }

    #[test]
    fn the_arrow_trails_behind_its_tip() {
        let mut out = MeshPart::default();
        push_arrow(&mut out, [1.0, 1.0, 1.0], 0.0, [1, 2, 3], [0, 255]);
        let z = out.vertices.iter().map(|v| v.pos[2]);
        let (lo, hi) = z.fold((9.0_f32, -9.0_f32), |a, z| (a.0.min(z), a.1.max(z)));
        assert!((hi - 1.0).abs() < 1e-5 && (lo - (1.0 - ARROW_LENGTH)).abs() < 1e-5);
    }
}
