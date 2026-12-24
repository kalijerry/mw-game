//! 从 `aero` 拆出：`read`、`apply`。

use super::*;

impl AeroSurfaceSet {
    /// 从载具格子读取并归类主翼、副翼、水平升降尾翼与垂直方向舵。
    pub(crate) fn read(grid: &Grid, center: Vector) -> Self {
        let Some((lo, hi)) = grid.bounds() else {
            return Self::default();
        };
        let half_z = ((hi[2] - lo[2] + 1) as f32 * 0.5).max(1.0);
        let mut main_x = Vec::new();
        let mut tail_x = Vec::new();
        let mut fin_y = Vec::new();
        for (c, cell) in grid.iter() {
            let at = point(mid(c));
            let aft = (at.z - center.z) / half_z;
            match cell.part {
                Part::Wing if aft > 0.45 => tail_x.push(at.x),
                Part::Wing => main_x.push(at.x),
                Part::Fin => fin_y.push(at.y),
                _ => {}
            }
        }
        let main_ar = span_ar(&mut main_x, 4.0);
        let tail_ar = span_ar(&mut tail_x, 3.0);
        let fin_ar = span_ar(&mut fin_y, 2.0);
        let half_span = if main_x.is_empty() {
            1.0
        } else {
            main_x
                .iter()
                .map(|x| (x - center.x).abs())
                .fold(0.0f32, f32::max)
                .max(1.0)
        };
        let mut foils = Vec::new();
        for (c, cell) in grid.iter() {
            let at = point(mid(c));
            let aft = (at.z - center.z) / half_z;
            match cell.part {
                Part::Wing => {
                    let is_tail = aft > 0.45;
                    let rel_x = (at.x - center.x) / half_span;
                    let roll = if !is_tail && rel_x.abs() > 0.45 {
                        -rel_x.signum()
                    } else {
                        0.0
                    };
                    foils.push(Foil {
                        cell: c,
                        at,
                        normal: Vector::Y,
                        aspect_ratio: if is_tail { tail_ar } else { main_ar },
                        camber: if is_tail { 0.0 } else { MAIN_WING_CAMBER },
                        pitch: if is_tail { -1.0 } else { 0.0 },
                        roll,
                        yaw: 0.0,
                    });
                }
                Part::Fin => foils.push(Foil {
                    cell: c,
                    at,
                    normal: Vector::X,
                    aspect_ratio: fin_ar,
                    camber: 0.0,
                    pitch: 0.0,
                    roll: 0.0,
                    yaw: if aft >= 0.0 { 1.0 } else { -1.0 },
                }),
                _ => {}
            }
        }
        Self {
            foils,
            main_wing_area: main_x.len() as f32,
        }
    }

    /// 评估所有翼面与舵面的升力和阻力并施加在真实作用点 `r_i`。
    ///
    /// 局地来流 `v_local = v_CoM + omega × (r_i - r_CoM) + v_propwash - v_wind`：
    /// 升力严格垂直于来流，阻力严格反向于来流，因此负向来流不会把诱导阻力翻转为推力。
    pub(crate) fn apply(
        &self,
        f: &mut Frame,
        c: &Controls,
        washes: &[PropWash],
        armor: Option<&CraftArmor>,
        (rho_air, rho_water, wind, dt): (f32, f32, Vector, f32),
    ) {
        if self.foils.is_empty() {
            return;
        }
        let fwd = f.turn(Vector::new(0.0, 0.0, -1.0));
        let crew = (dt * self.foils.len() as f32).max(1e-6);
        for foil in &self.foils {
            let p = f.out(foil.at);
            let wet = f.wet(p);
            let rho = rho_air * (1.0 - wet) + rho_water * wet;
            if rho <= 0.0 {
                continue;
            }
            let mut v_rel = f.velocity_at(p) - wind;
            for w in washes {
                v_rel += w.velocity_at(p);
            }
            let v_sq = v_rel.length_squared();
            if v_sq < 1e-4 {
                continue;
            }
            let v_mag = v_sq.sqrt();
            let flow_dir = v_rel / v_mag;
            let n = f.turn(foil.normal);
            let v_n = v_rel.dot(n);
            let v_f = v_rel.dot(fwd);
            let alpha_raw = (-v_n).atan2(v_f);
            let bend = (foil.pitch * c.lift + foil.roll * c.steer - foil.yaw * c.steer)
                .clamp(-1.0, 1.0)
                * MAX_CONTROL_DEFLECT;
            let deg = armor.map_or(AeroCellDegrade::INTACT, |a| a.aero_degrade(foil.cell));
            let coeffs = foil_coeffs(
                alpha_raw + foil.camber + bend,
                foil.aspect_ratio,
                DEFAULT_CL_MAX * deg.cl_max_scale,
                DEFAULT_OSWALD_E,
            );
            let q = 0.5 * rho * v_sq;
            // 升力方向垂直于局地相对来流，指向翼面法向正侧。
            let lift_dir = (n - flow_dir * n.dot(flow_dir)).normalize_or_zero();
            if lift_dir.length_squared() > 0.0 {
                let raw_lift = q * coeffs.cl * deg.lift_scale;
                let max_lift = f.heft(p, lift_dir) * (v_mag * 0.85) / crew;
                f.push_lift(lift_dir * raw_lift.clamp(-max_lift, max_lift), p);
            }
            // 阻力方向始终反平行于局地相对来流，任何迎角与倒流下都只做耗散。
            let raw_drag = q * (coeffs.cd + deg.drag_add);
            let max_drag = f.heft(p, flow_dir) * v_mag / crew;
            f.push_drag(-flow_dir * raw_drag.min(max_drag), p);
            f.note_stall(coeffs.stall);
        }
    }
}
