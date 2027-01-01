//! 浮力和稳性结算。小载具逐格累加，大载具走 [`super::bulk`] 的分块汇总。

use super::*;

/// 浮力累加器。
pub(super) struct Total<'a> {
    holds: &'a [Hold],
    local_n: Vector,
    /// 单位立方体在水面法向上的半高。
    pub ext: f32,
    pub has_openings: bool,
    pub v_disp: f32,
    pub moment: Vector,
    pub draft: f32,
    pub freeboard: f32,
    wp: Waterplane,
}

impl<'a> Total<'a> {
    fn new(holds: &'a [Hold], local_n: Vector) -> Self {
        Self {
            holds,
            local_n,
            ext: 0.5 * (local_n.x.abs() + local_n.y.abs() + local_n.z.abs()),
            has_openings: holds.iter().any(|h| !h.gas && !h.openings.is_empty()),
            v_disp: 0.0,
            moment: Vector::ZERO,
            draft: 0.0,
            freeboard: f32::INFINITY,
            wp: Waterplane::default(),
        }
    }

    /// 舱壁格的空隙还能排开多少水；不是舱壁为零。
    pub fn wall_dry(&self, hold: u32) -> f32 {
        match self.holds.get(hold as usize) {
            Some(h) if h.breached => 1.0 - h.flood,
            Some(_) => 1.0,
            None => 0.0,
        }
    }

    /// 计入一块排水体积，`at` 是它的形心（外面坐标）。
    pub fn add(&mut self, volume: f32, at: Vector) {
        self.v_disp += volume;
        self.moment += at * volume;
    }

    /// 涌浪下按半对角线与最陡坡度保守估计截断所需的竖直半高。
    pub fn bound(&self, f: &Frame) -> f32 {
        if f.water().waves.is_some() {
            1.0
        } else {
            self.ext
        }
    }

    /// 一次解析采样给出水深与切平面。只有相交的格子需要做多面体截断。
    fn clip(&self, f: &Frame, p: Vector, level: f32) -> (f32, f32, Vector) {
        let mut d = (level - p.y) * f.water().normal.y;
        let (n, dist) = if let Some(waves) = &f.water().waves {
            let wave = waves.sample([p.x.into(), 0.0, p.z.into()], 0.0);
            d += wave.height as f32;
            let n = Vector::from(wave.normal.map(|v| v as f32));
            (f.un_turn(n), d * n.y)
        } else {
            (self.local_n, d)
        };
        let ext = 0.5 * (n.x.abs() + n.y.abs() + n.z.abs());
        if dist >= ext {
            return (d, 1.0, Vector::ZERO);
        }
        if dist <= -ext {
            return (d, 0.0, Vector::ZERO);
        }
        let (sub, offset) = cell_submerged(dist, n);
        (d, sub, offset)
    }

    /// 一个实心格：中心在外面坐标 `p_w`，静水高度为 `level`。
    pub fn solid(&mut self, f: &Frame, c: &HydroCell, p_w: Vector, level: Option<f32>) {
        let Some(level) = level.filter(|v| v.is_finite()) else {
            return;
        };
        let ext = self.ext;
        let (d, sub, off_l) = self.clip(f, p_w, level);
        if sub <= 0.0 {
            if c.hull_wall && !self.has_openings {
                self.freeboard = self.freeboard.min(-d + ext);
            }
            return;
        }
        let wall_dry = if c.hull_wall {
            self.wall_dry(c.wall_hold)
        } else {
            0.0
        };
        let dv = (c.volume_fraction + (1.0 - c.volume_fraction) * wall_dry) * sub;
        self.add(dv, p_w + f.turn(off_l));
        self.draft = self.draft.max(d + ext);
        if sub < 1.0 || d <= ext + 0.02 {
            self.wp.add(c.at);
        }
    }

    /// 一个舱室空格，返回它没在水下的体积。
    pub fn room(&mut self, f: &Frame, at: Vector, p_w: Vector, level: Option<f32>) -> f32 {
        let Some(level) = level.filter(|v| v.is_finite()) else {
            return 0.0;
        };
        let (d, sub, off_l) = self.clip(f, p_w, level);
        if sub <= 0.0 {
            return 0.0;
        }
        self.add(sub, p_w + f.turn(off_l));
        if sub < 1.0 || d <= self.ext + 0.02 {
            self.wp.add(at);
        }
        sub
    }
}

/// 施加阿基米德排水浮力与气囊热力浮力，返回本步水动力与稳性诊断读数。
pub(crate) fn apply_buoyancy(
    f: &mut Frame,
    cells: &HydroCells,
    holds: &[Hold],
    heat: f32,
    med: &MediumSample,
    gravity_vec: Vector,
    flood_mass: f32,
) -> HydroStatus {
    let g_mag = gravity_vec.length();
    let rho_w = med.water_density as f32;
    let gas_cell = gas_lift_per_cell(med, g_mag, heat);
    let up = if g_mag > 1e-6 {
        -gravity_vec / g_mag
    } else {
        Vector::Y
    };
    let (mut total_hold_vol, mut weighted_flood) = (0.0f32, 0.0f32);
    for h in holds {
        if h.gas {
            if gas_cell > 0.0 && !h.cells.is_empty() {
                let sum: Vector = h.cells.iter().copied().sum();
                f.push_buoyancy(
                    up * (gas_cell * h.cells.len() as f32),
                    f.out(sum / h.cells.len() as f32),
                );
            }
        } else {
            total_hold_vol += h.volume();
            weighted_flood += h.flood * h.volume();
        }
    }
    let flood_fraction = if total_hold_vol > 0.0 {
        weighted_flood / total_hold_vol
    } else {
        0.0
    };
    if !f.near_water() || rho_w <= 0.0 {
        return HydroStatus {
            flood_mass,
            flood_fraction,
            ..HydroStatus::default()
        };
    }
    let local_n = f.un_turn(f.water().normal).normalize_or(Vector::Y);
    let mut total = Total::new(holds, local_n);
    match cells {
        HydroCells::None => {}
        HydroCells::Each(cells) => {
            for c in cells {
                let p_w = f.out(c.at);
                total.solid(f, c, p_w, f.water().level_at(p_w));
            }
        }
        HydroCells::Bulk { solids, .. } => bulk::solids(f, solids, &mut total),
    }
    let (mut cavity_air_sub, mut fs_t, mut fs_l) = (0.0f32, 0.0f32, 0.0f32);
    for (i, h) in holds.iter().filter(|h| !h.gas).enumerate() {
        let hold_sub = if let HydroCells::Bulk { rooms, .. } = cells {
            bulk::room(f, &rooms[i], &mut total)
        } else {
            let mut sum = 0.0f32;
            for &c_at in &h.cells {
                let p_w = f.out(c_at);
                sum += total.room(f, c_at, p_w, f.water().level_at(p_w));
            }
            sum
        };
        cavity_air_sub += (hold_sub - h.flood * h.volume()).max(0.0);
        fs_t += h.free_surface_i.0;
        fs_l += h.free_surface_i.1;
        for &op in &h.openings {
            total.freeboard = total.freeboard.min(-f.water().depth(f.out(op)));
        }
    }
    let Total {
        v_disp,
        moment: cob_moment,
        draft,
        freeboard,
        wp,
        ..
    } = total;
    let water_normal = f.water().normal;
    let freeboard = if freeboard.is_finite() {
        freeboard
    } else {
        0.0
    };
    if v_disp <= 1e-6 {
        return HydroStatus {
            draft,
            freeboard,
            flood_mass,
            flood_fraction,
            ..HydroStatus::default()
        };
    }
    let cob = cob_moment / v_disp;
    f.push_buoyancy(-gravity_vec * (rho_w * v_disp), cob);
    let (i_wp_t, i_wp_l) = wp.moments();
    let kb_minus_kg = (cob - f.center).dot(water_normal);
    HydroStatus {
        draft,
        freeboard,
        displacement: v_disp,
        buoyancy_center: cob.into(),
        gm_transverse: kb_minus_kg + (i_wp_t - fs_t) / v_disp,
        gm_longitudinal: kb_minus_kg + (i_wp_l - fs_l) / v_disp,
        cavity_air_submerged: cavity_air_sub,
        flood_mass,
        flood_fraction,
    }
}
