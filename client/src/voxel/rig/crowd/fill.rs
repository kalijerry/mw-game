//! 从 `crowd` 拆出：`fill`、`turned_box`、`still_groups` 等。

use super::*;

/// 盒子绕原点转过以后的外框。
pub(super) fn turned_box(turn: Quat, lo: Vec3, hi: Vec3) -> (Vec3, Vec3) {
    if turn == Quat::IDENTITY {
        return (lo, hi);
    }
    let (mid, half) = ((lo + hi) / 2., (hi - lo) / 2.);
    let axes = Mat3::from_quat(turn);
    let reach =
        axes.x_axis.abs() * half.x + axes.y_axis.abs() * half.y + axes.z_axis.abs() * half.z;
    let mid = turn * mid;
    (mid - reach, mid + reach)
}

/// 静止的组按出现的状态并成几组，一组一次画完。
pub(super) fn still_groups(rig: &Rig) -> Vec<Group> {
    let mut out: Vec<Group> = Vec::new();
    for g in rig.groups.iter().filter(|g| g.ops.is_empty()) {
        match out.iter_mut().find(|o| o.when == g.when) {
            Some(same) => same.solids.extend(g.solids.iter().cloned()),
            None => out.push(g.clone()),
        }
    }
    out
}

impl Default for Print {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Share {
    pub(super) fn fill(
        &mut self,
        kinds: &[Kind],
        shapes: usize,
        stands: &[Stand],
        view: &Viewpoint,
    ) {
        self.bins.resize_with(shapes, Default::default);
        self.bins.iter_mut().flatten().for_each(Vec::clear);
        self.order = Print::default();
        for s in stands {
            let Some(kind) = kinds.get(s.rig as usize) else {
                continue;
            };
            let at = (DVec3::from(s.placed.at) - view.eye).as_vec3();
            let size = Vec3::from(kind.rig.size.map(|n| n as f32));
            let wide = Vec3::new(size.x.max(size.z), size.y, size.x.max(size.z));
            // 部件会伸出机身，烟会往上飘。
            let (lo, hi) = (-Vec3::splat(1.), wide + Vec3::new(1., 3., 1.));
            let (lo, hi) = turned_box(s.placed.tilt, lo, hi);
            // 相对眼睛的外框。
            let (lo, hi) = (at + lo, at + hi);
            let seen = view.frustum.intersects_aabb(lo.into(), hi.into());
            let away = Vec3::ZERO.clamp(lo, hi).length().max(1.);
            if !seen && away > 48. {
                continue;
            }
            let world = kind.rig.stand(&s.placed, s.placed.at);
            for (i, part) in kind.parts.iter().enumerate() {
                let ratio = part.radius / UNITS / away;
                let fine = ratio > FINE;
                if ratio < GONE || !(seen || fine) || !part.group.shown(s.placed.look) {
                    continue;
                }
                // 机身不动，省掉一次相乘。
                let m = if part.group.ops.is_empty() {
                    world
                } else if let Some(pose) = part.group.pose(&s.placed) {
                    world * pose
                } else {
                    continue;
                };
                let shape = part.shape + u32::from(!fine);
                let bin = match (seen, fine) {
                    (false, _) => 0,
                    (true, true) => 1,
                    (true, false) => 2,
                };
                // 转动按单精度算，最后才加上世界位置。
                let mut rows = [m.row(0), m.row(1), m.row(2)].map(|r| r.to_array().map(f64::from));
                for (row, at) in rows.iter_mut().zip(s.placed.at) {
                    row[3] += at;
                }
                self.bins[shape as usize][bin].push(PartInstance {
                    rows,
                    light: s.placed.light,
                });
                self.order.add(s.id);
                self.order
                    .add((i as u64) << 32 | u64::from(shape) << 2 | bin as u64);
            }
        }
    }
}

impl Print {
    pub(super) fn add(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
}
