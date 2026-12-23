//! 载具质量、质心与 3×3 对称惯量张量的 `f64` 增量缓存。
//!
//! 内部以参考锚点 `anchor` 为原点维护总质量、一阶矩与惯量张量分量（`xx yy zz xy xz yz`）：
//! - 单格增删改及载货质量增量变更只需 `O(1)` 叠加 `ΔM`、`Δ(M·r)`、`ΔI`；
//! - 批量编辑调用 [`MassCache::rebuild`] 统一重算一次；
//! - 累计增量编辑达到 [`RECOMPUTE_AFTER_EDITS`] 或检测到潜在抵消误差/非法值时自动标记重校。
use crate::cell::{Cell, Cell3};
use crate::grid::{mid, Grid, Mass};
use std::collections::BTreeMap;

/// 连续增量编辑多少次后自动触发全量重校，避免长期浮点误差累积。
pub const RECOMPUTE_AFTER_EDITS: u32 = 256;

/// 附加在载具某格上的动态载货质量增量（例如箱子/储罐内容，仅作只读质量输入）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CargoMassDelta {
    /// 所在格坐标（载具局部静止格子坐标）。
    pub cell: Cell3,
    /// 附加质量（必须有限且非负）。
    pub mass: f32,
    /// 相对该格中心 `mid(cell)` 的局部偏移（格）。
    pub local_offset: [f32; 3],
}

impl CargoMassDelta {
    /// 校验载货质量与偏移均为有限数且质量非负。
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.mass.is_finite() && self.mass >= 0.0 && self.local_offset.iter().all(|v| v.is_finite())
    }

    /// 载货质量在载具格子坐标系中的绝对作用点。
    #[must_use]
    pub fn position(&self) -> [f64; 3] {
        let m = mid(self.cell);
        std::array::from_fn(|i| f64::from(m[i]) + f64::from(self.local_offset[i]))
    }
}

/// 单位质量立方体在给定外形体积分数下的各向同性自转惯量系数。
///
/// 实心满格（`vf = 1.0`）精确为 `1/6`；按等效立方体边长 `vf^(1/3)` 缩放为 `vf^(2/3) / 6`。
#[must_use]
pub fn self_inertia_factor(volume_fraction: f64) -> f64 {
    let vf = volume_fraction.clamp(0.0, 1.0);
    if vf == 0.0 {
        0.0
    } else if vf == 1.0 {
        1.0 / 6.0
    } else {
        let s = vf.cbrt();
        (s * s) / 6.0
    }
}

fn cell_valid(cell: &Cell) -> bool {
    cell.mass.is_finite()
        && cell.mass >= 0.0
        && cell.volume_fraction.is_finite()
        && (0.0..=1.0).contains(&cell.volume_fraction)
}

/// 以固定锚点累积的 `f64` 质量分布缓存。
#[derive(Clone, Debug, Default)]
pub struct MassCache {
    anchor: [f64; 3],
    total_m: f64,
    first_moment: [f64; 3],
    /// 绕 `anchor` 的惯量张量（`xx yy zz xy xz yz`）。
    inertia_anchor: [f64; 6],
    max_element_m: f64,
    edits_since_recompute: u32,
    dirty: bool,
    has_invalid: bool,
}

impl MassCache {
    /// 创建空缓存。
    #[must_use]
    pub const fn new() -> Self {
        Self {
            anchor: [0.0; 3],
            total_m: 0.0,
            first_moment: [0.0; 3],
            inertia_anchor: [0.0; 6],
            max_element_m: 0.0,
            edits_since_recompute: 0,
            dirty: false,
            has_invalid: false,
        }
    }

    /// 由现有 [`Grid`] 全量构建精确缓存。
    #[must_use]
    pub fn from_grid(grid: &Grid) -> Self {
        let mut cache = Self::new();
        cache.rebuild(grid.cells_map(), grid.cargo());
        cache
    }

    /// 全量精确重算（同时将参考锚点重新对齐至当前质心，抑制远坐标精度损失）。
    pub fn rebuild(&mut self, cells: &BTreeMap<Cell3, Cell>, cargo: &[CargoMassDelta]) {
        *self = Self::new();
        let mut sum_m = 0.0f64;
        let mut sum_mr = [0.0f64; 3];
        let mut max_m = 0.0f64;
        for (&at, cell) in cells {
            if !cell_valid(cell) {
                self.has_invalid = true;
                return;
            }
            let w = f64::from(cell.mass);
            let p = mid(at).map(f64::from);
            sum_m += w;
            max_m = max_m.max(w);
            for i in 0..3 {
                sum_mr[i] += w * p[i];
            }
        }
        for delta in cargo {
            if !delta.is_valid() {
                self.has_invalid = true;
                return;
            }
            let w = f64::from(delta.mass);
            let p = delta.position();
            sum_m += w;
            max_m = max_m.max(w);
            for i in 0..3 {
                sum_mr[i] += w * p[i];
            }
        }
        if sum_m > 0.0 {
            self.anchor = sum_mr.map(|v| v / sum_m);
        }
        self.max_element_m = max_m;
        for (&at, cell) in cells {
            let p = mid(at).map(f64::from);
            let w = f64::from(cell.mass);
            let i_self = w * self_inertia_factor(f64::from(cell.volume_fraction));
            self.accumulate(w, p, i_self, 1.0);
        }
        for delta in cargo {
            self.accumulate(f64::from(delta.mass), delta.position(), 0.0, 1.0);
        }
    }

    /// 以 `O(1)` 增量更新单个方块的添加、移除或替换。
    pub fn apply_cell(&mut self, at: Cell3, old: Option<&Cell>, new: Option<&Cell>) {
        if self.has_invalid || self.dirty {
            self.dirty = true;
            return;
        }
        if old.is_some_and(|c| !cell_valid(c)) || new.is_some_and(|c| !cell_valid(c)) {
            self.has_invalid = true;
            self.dirty = true;
            return;
        }
        let p = mid(at).map(f64::from);
        if let Some(c) = old {
            let w = f64::from(c.mass);
            let i_self = w * self_inertia_factor(f64::from(c.volume_fraction));
            self.accumulate(w, p, i_self, -1.0);
        }
        if let Some(c) = new {
            let w = f64::from(c.mass);
            let i_self = w * self_inertia_factor(f64::from(c.volume_fraction));
            self.max_element_m = self.max_element_m.max(w);
            self.accumulate(w, p, i_self, 1.0);
        }
        self.record_edit();
    }

    /// 以 `O(1)` 增量更新单条动态载货质量增量。
    pub fn apply_cargo(&mut self, old: Option<&CargoMassDelta>, new: Option<&CargoMassDelta>) {
        if self.has_invalid || self.dirty {
            self.dirty = true;
            return;
        }
        if old.is_some_and(|d| !d.is_valid()) || new.is_some_and(|d| !d.is_valid()) {
            self.has_invalid = true;
            self.dirty = true;
            return;
        }
        if let Some(d) = old {
            self.accumulate(f64::from(d.mass), d.position(), 0.0, -1.0);
        }
        if let Some(d) = new {
            let w = f64::from(d.mass);
            self.max_element_m = self.max_element_m.max(w);
            self.accumulate(w, d.position(), 0.0, 1.0);
        }
        self.record_edit();
    }

    /// 是否已到达重校阈值或因非法/抵消误差需要全量重算。
    #[must_use]
    pub const fn needs_rebuild(&self) -> bool {
        self.dirty || self.edits_since_recompute >= RECOMPUTE_AFTER_EDITS
    }

    /// 返回自上次全量重算以来的增量编辑次数。
    #[must_use]
    pub const fn edits_since_recompute(&self) -> u32 {
        self.edits_since_recompute
    }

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

    fn accumulate(&mut self, weight: f64, pos: [f64; 3], self_inertia: f64, sign: f64) {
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

    fn record_edit(&mut self) {
        self.edits_since_recompute = self.edits_since_recompute.saturating_add(1);
        if self.edits_since_recompute >= RECOMPUTE_AFTER_EDITS
            || !self.total_m.is_finite()
            || (self.max_element_m > 0.0 && self.total_m < 1e-6 * self.max_element_m)
        {
            self.dirty = true;
        }
    }
}
