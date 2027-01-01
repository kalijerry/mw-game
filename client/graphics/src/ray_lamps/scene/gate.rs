//! 沿灯的方向寻找足够宽的轴对齐实心屏障，控制方向缓存的启用成本。

pub(super) fn enough_walls(
    eye: [f32; 3],
    lights: impl Iterator<Item = [f32; 4]>,
    solid: impl Fn([i32; 3]) -> bool,
) -> bool {
    lights
        .filter(|&lamp| wall_between(eye, lamp, &solid))
        .take(2)
        .count()
        == 2
}

fn wall_between(eye: [f32; 3], lamp: [f32; 4], solid: &impl Fn([i32; 3]) -> bool) -> bool {
    let d: [f32; 3] = std::array::from_fn(|axis| lamp[axis] - eye[axis]);
    let reach = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    let range = lamp[3].min(40.);
    if !(144. ..=range * range).contains(&reach) || d[1] * d[1] > 0.09 * reach {
        return false;
    }
    let (forward, across) = if d[0].abs() >= d[2].abs() {
        (0, 2)
    } else {
        (2, 0)
    };
    let start = eye[forward].floor() as i32;
    let sign = if d[forward] > 0. { 1 } else { -1 };
    let inv = 1. / d[forward];
    for off in 2..(d[forward].abs() as i32 - 1) {
        let plane = start + off * sign;
        let t = (plane as f32 + 0.5 - eye[forward]) * inv;
        let mut at = [
            (eye[0] + d[0] * t).floor() as i32,
            (eye[1] + d[1] * t).floor() as i32,
            (eye[2] + d[2] * t).floor() as i32,
        ];
        at[forward] = plane;
        // 先查中心，再确认连续两行各有五格，跳过地面薄层、单棵树和零散格。
        let row = |dy| {
            let mut voxel = at;
            voxel[1] += dy;
            solid(voxel)
                && [-1, 1, -2, 2].into_iter().all(|dx| {
                    let mut next = voxel;
                    next[across] += dx;
                    solid(next)
                })
        };
        if row(0) && (row(-1) || row(1)) {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wall_gate_requires_two_lights_and_contiguous_solid_rows() {
        let eye = [0.25, 1.6, 0.25];
        let lamps = [
            [14.75, 1.85, -3.95, 32.],
            [15.05, 2.10, -6.65, 32.],
            [15.35, 2.35, -9.35, 32.],
        ];
        let wall = |[x, y, z]: [i32; 3]| x == 6 && (0..=3).contains(&y) && (-14..=0).contains(&z);
        assert!(enough_walls(eye, lamps.into_iter(), wall));
        assert!(!enough_walls(eye, lamps.into_iter().take(1), wall));
        assert!(!enough_walls(eye, lamps.into_iter(), |[_, y, _]| y == 0));
        assert!(!enough_walls(eye, lamps.into_iter(), |p| {
            wall(p) && p[2] % 3 == 0
        }));
        assert!(enough_walls(
            [eye[2], eye[1], -eye[0]],
            lamps.map(|[x, y, z, r]| [z, y, -x, r]).into_iter(),
            |[x, y, z]| wall([-z, y, x]),
        ));
    }
}
