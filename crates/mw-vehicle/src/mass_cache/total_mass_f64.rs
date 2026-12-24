//! 从 `mass_cache` 拆出：`total_mass_f64`、`center_f64`、`inertia_f64` 等。

use super::*;

impl MassCache {
    /// 返回当前 `f64` 总质量。
    #[must_use]
    pub const fn total_mass_f64(&self) -> f64 {
        self.total_m
    }

    /// 以 `O(1)` 平行轴平移至质心并返回 `f64` 质心坐标。
    #[must_use]
    pub fn center_f64(&self) -> Option<[f64; 3]> {
        if self.has_invalid || !self.total_m.is_finite() || self.total_m <= 0.0 {
            return None;
        }
        let inv = 1.0 / self.total_m;
        Some(std::array::from_fn(|i| {
            self.anchor[i] + self.first_moment[i] * inv
        }))
    }

    /// 以 `O(1)` 平行轴平移至质心并返回 `f64` 对称惯量张量（`xx yy zz xy xz yz`）。
    #[must_use]
    pub fn inertia_f64(&self) -> Option<[f64; 6]> {
        if self.has_invalid || !self.total_m.is_finite() || self.total_m <= 0.0 {
            return None;
        }
        let m = self.total_m;
        let [cx, cy, cz] = self.first_moment.map(|v| v / m);
        let t = self.inertia_anchor;
        let clamp_diag = |v: f64| {
            if v < 0.0 && v > -1e-9 {
                0.0
            } else {
                v
            }
        };
        Some([
            clamp_diag(t[0] - m * (cy * cy + cz * cz)),
            clamp_diag(t[1] - m * (cx * cx + cz * cz)),
            clamp_diag(t[2] - m * (cx * cx + cy * cy)),
            t[3] + m * cx * cy,
            t[4] + m * cx * cz,
            t[5] + m * cy * cz,
        ])
    }

    /// 返回面向物理求解器的 `f32` 快照。
    #[must_use]
    pub fn snapshot(&self) -> Option<Mass> {
        let center = self.center_f64()?;
        let inertia = self.inertia_f64()?;
        if !center.iter().all(|v| v.is_finite()) || !inertia.iter().all(|v| v.is_finite()) {
            return None;
        }
        Some(Mass {
            mass: self.total_m as f32,
            center: center.map(|v| v as f32),
            inertia: inertia.map(|v| v as f32),
        })
    }

    pub(super) fn accumulate(&mut self, weight: f64, pos: [f64; 3], self_inertia: f64, sign: f64) {
        let w = sign * weight;
        let dx = pos[0] - self.anchor[0];
        let dy = pos[1] - self.anchor[1];
        let dz = pos[2] - self.anchor[2];
        self.total_m += w;
        self.first_moment[0] += w * dx;
        self.first_moment[1] += w * dy;
        self.first_moment[2] += w * dz;
        let s_i = sign * self_inertia;
        self.inertia_anchor[0] += s_i + w * (dy * dy + dz * dz);
        self.inertia_anchor[1] += s_i + w * (dx * dx + dz * dz);
        self.inertia_anchor[2] += s_i + w * (dx * dx + dy * dy);
        self.inertia_anchor[3] -= w * dx * dy;
        self.inertia_anchor[4] -= w * dx * dz;
        self.inertia_anchor[5] -= w * dy * dz;
    }

    pub(super) fn record_edit(&mut self) {
        self.edits_since_recompute = self.edits_since_recompute.saturating_add(1);
        if self.edits_since_recompute >= RECOMPUTE_AFTER_EDITS
            || !self.total_m.is_finite()
            || (self.max_element_m > 0.0 && self.total_m < 1e-6 * self.max_element_m)
        {
            self.dirty = true;
        }
    }
}
