//! 听者周围的环境：头在不在水里，头顶有没有遮挡，以及六方向空间封闭度。

use mw_audio::{Surface, Surroundings};
use mw_world::{coord, BlockPos, Coord};

/// 头顶往上找几格算有顶。
const ROOF_REACH: i32 = 12;
/// 六方向封闭度探测步数（格）。
const ENCLOSURE_REACH: i32 = 12;
/// 全封闭空间对应的封闭度上限，与音频混响上限保持一致。
pub(super) const MAX_ENCLOSURE: f32 = 0.85;
/// 六个正交探测方向（`+X, -X, +Y, -Y, +Z, -Z`）。
const DIRS: [[Coord; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// 草与水不算硬遮挡或屋顶。
fn is_solid(s: Surface) -> bool {
    !matches!(s, Surface::Grass | Surface::Water)
}

/// `surface` 返回某格的材质，空气为 `None`。树叶和草不算屋顶。
pub(super) fn around(eye: [f32; 3], surface: impl Fn(BlockPos) -> Option<Surface>) -> Surroundings {
    let [x, y, z] = eye.map(|v| v.floor() as Coord);
    let underwater = surface(BlockPos::new(x, y, z)) == Some(Surface::Water);
    let sheltered = (1..=ROOF_REACH)
        .any(|up| surface(BlockPos::new(x, y + coord(up), z)).is_some_and(is_solid));
    Surroundings {
        underwater,
        sheltered,
    }
}

/// 沿六个正交方向做网格步进探测，返回平滑封闭度（`0.0` 露天到 `MAX_ENCLOSURE` 全封闭）。
pub(super) fn enclosure(eye: [f32; 3], surface: impl Fn(BlockPos) -> Option<Surface>) -> f32 {
    if !eye[0].is_finite() || !eye[1].is_finite() || !eye[2].is_finite() {
        return 0.0;
    }
    let origin = eye.map(|v| v.floor() as Coord);
    let sum: f32 = DIRS
        .iter()
        .map(|&dir| trace_dir(origin, dir, &surface))
        .sum();
    ((sum / DIRS.len() as f32) * MAX_ENCLOSURE).clamp(0.0, MAX_ENCLOSURE)
}

fn trace_dir(
    origin: [Coord; 3],
    dir: [Coord; 3],
    surface: &impl Fn(BlockPos) -> Option<Surface>,
) -> f32 {
    for step in 1..=ENCLOSURE_REACH {
        let d = coord(step);
        let p = BlockPos::new(
            origin[0] + dir[0] * d,
            origin[1] + dir[1] * d,
            origin[2] + dir[2] * d,
        );
        if surface(p).is_some_and(is_solid) {
            return 1.0 - (step - 1) as f32 / ENCLOSURE_REACH as f32;
        }
    }
    0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_roof_shelters_but_leaves_and_open_sky_do_not() {
        let eye = [0.5, 1.5, 0.5];
        let at = |height, surface| move |p: BlockPos| (p.y == height).then_some(surface);
        assert!(!around(eye, |_| None).sheltered);
        assert!(around(eye, at(5, Surface::Stone)).sheltered);
        assert!(!around(eye, at(5, Surface::Grass)).sheltered);
        assert!(around(eye, at(1, Surface::Water)).underwater);
    }
}
