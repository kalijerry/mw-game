//! 箭的造型：箭杆、箭镞和尾羽，沿飞行方向摆。俯仰由插值时算出的前倾角给。

use crate::voxel::drops::push_box;
use crate::voxel::mesh::MeshPart;

/// 在飞的箭在生物台账里的种类名，和 `mw-mod-combat` 一致。
pub const ARROW_KIND: &str = "base:shot_arrow";
/// 从箭头尖到箭尾的长度（米）。
pub const ARROW_LENGTH: f32 = 0.8;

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
    let [shaft, head, feather] = tiles;
    let (s, c) = yaw.sin_cos();
    let back = |d: f32| [tip[0] - s * d, tip[1], tip[2] - c * d];
    let mut part = |d: f32, half: [f32; 3], tile: u16| {
        push_box(out, back(d), half, yaw, [tile; 6], light);
    };
    part(0.06, [0.045, 0.045, 0.06], head);
    part(0.43, [0.022, 0.022, 0.31], shaft);
    // 两片交叉的尾羽。
    part(0.71, [0.065, 0.006, 0.09], feather);
    part(0.71, [0.006, 0.065, 0.09], feather);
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
    fn the_arrow_trails_behind_its_tip() {
        let mut out = MeshPart::default();
        push_arrow(&mut out, [1.0, 1.0, 1.0], 0.0, [1, 2, 3], [0, 255]);
        let z = out.vertices.iter().map(|v| v.pos[2]);
        let (lo, hi) = z.fold((9.0_f32, -9.0_f32), |a, z| (a.0.min(z), a.1.max(z)));
        assert!((hi - 1.0).abs() < 1e-5 && (lo - (1.0 - ARROW_LENGTH)).abs() < 1e-5);
    }
}
