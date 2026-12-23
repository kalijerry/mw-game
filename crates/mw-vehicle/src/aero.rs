//! 有限翼展翼型气动模型：局地气流速度、迎角、失速曲线、诱导阻力与螺旋桨滑流尾流锥。
//!
//! 坐标系遵循决策 0013 右手约定：前方 `-Z`、右方 `+X`、上方 `+Y`。
//! - `+X` 力矩为抬头（`pitch-up`），由尾翼向下力 `r_z * F_y` 产生；
//! - `+Y` 力矩为左偏航（`yaw-left`），由垂尾向 `+X` 力产生；
//! - `+Z` 力矩为左滚转（`roll-left`），由右翼向上 / 左翼向下差动升力产生。
//!
//! 所有计算只依赖显式输入与游戏步长，不读取墙钟或使用线程。
use crate::armor::{AeroCellDegrade, CraftArmor};
use crate::body::Frame;
use crate::cell::{Cell3, Part};
use crate::drive::Controls;
use crate::grid::{mid, Grid};
use crate::propulsion::PropWash;
use crate::skin::point;
use rapier3d::prelude::Vector;
use std::f32::consts::PI;

/// 有限翼展主翼默认最大升力系数 `C_Lmax`（决策 0013，待实机校准）。
pub const DEFAULT_CL_MAX: f32 = 1.5;
/// 奥斯瓦尔德效率因子 `e`（典型区间 `0.70..=0.85`）。
pub const DEFAULT_OSWALD_E: f32 = 0.80;
/// 清洁翼型零升寄生阻力系数 `C_D0`（与机身寄生阻力分离，避免重复计算）。
pub const FOIL_CD0: f32 = 0.025;
/// 失速后平板近似最大升力系数 `C_L_plate`（`C_L -> C_L_plate * sin(2α)`）。
pub const FLAT_PLATE_CL: f32 = 1.1;
/// 失速后平板近似法向压差阻力系数 `C_D_plate`（`sin²(α)` 项）。
pub const FLAT_PLATE_CD: f32 = 1.8;
/// 主翼轻微正弯度等效零升迎角（弧度，仅提供巡航弯度，零空速下升力仍严格为零）。
pub const MAIN_WING_CAMBER: f32 = 0.04;
/// 舵面最大等效迎角偏转（弧度，受失速曲线约束，不可绕过 `C_Lmax`）。
pub const MAX_CONTROL_DEFLECT: f32 = 0.22;
/// 失速过渡半宽（弧度，用于平滑连接线性段与平板失速段）。
const STALL_BLEND_RAD: f32 = 0.18;
/// 有效展弦比钳制区间，防止单格短翼数值发散。
const AR_MIN: f32 = 0.5;
const AR_MAX: f32 = 25.0;

/// 单个翼面/舵面单元的几何与操纵系数。
#[derive(Clone, Copy, Debug)]
pub(crate) struct Foil {
    pub cell: Cell3,
    pub at: Vector,
    pub normal: Vector,
    pub aspect_ratio: f32,
    pub camber: f32,
    /// 俯仰操纵系数：后置水平尾翼为 `-1.0`（拉杆产生 `-Y` 下压力与 `+X` 抬头力矩）。
    pub pitch: f32,
    /// 滚转操纵系数：右外翼为 `-1.0`、左外翼为 `+1.0`（右转时右翼减升、左翼增升）。
    pub roll: f32,
    /// 偏航操纵系数：后置垂尾为 `+1.0`、前置垂尾为 `-1.0`（右转时尾翼产生 `-X` 力）。
    pub yaw: f32,
}

/// 从载具网格整理的翼面气动几何参数。
#[derive(Clone, Debug, Default)]
pub(crate) struct AeroSurfaceSet {
    pub foils: Vec<Foil>,
    /// 主翼面积（格，不含后置水平升降尾翼）。
    pub main_wing_area: f32,
}

/// 单点翼型气动系数 `(C_L, C_D)` 计算结果。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoilCoeffs {
    /// 升力系数 `C_L`（垂直于局地相对来流）。
    pub cl: f32,
    /// 阻力系数 `C_D`（包含零升剖面阻力、诱导阻力与失速压差阻力，始终 `>= 0`）。
    pub cd: f32,
    /// 失速混合因子（`0.0` 完全附着，`1.0` 完全失速）。
    pub stall: f32,
}

/// 计算有限翼展升力斜率 `a_0 = 2π / (1 + 2 / AR)`（单位 `1/rad`）。
#[must_use]
pub fn finite_wing_slope(aspect_ratio: f32) -> f32 {
    let ar = aspect_ratio.clamp(AR_MIN, AR_MAX);
    2.0 * PI / (1.0 + 2.0 / ar)
}

/// 计算有限翼展升力与阻力系数（含平滑失速与诱导阻力，无 `0.35` 失速硬下限）。
///
/// `alpha_eff` 为包含翼型弯度与舵面等效偏转后的有效迎角（弧度），
/// 舵面偏转不会绕过 `cl_max` 或失速阻力陡升。
#[must_use]
pub fn foil_coeffs(alpha_eff: f32, aspect_ratio: f32, cl_max: f32, oswald_e: f32) -> FoilCoeffs {
    let ar = aspect_ratio.clamp(AR_MIN, AR_MAX);
    let e = oswald_e.clamp(0.1, 1.0);
    let peak = cl_max.max(0.2);
    let a0 = finite_wing_slope(ar);
    let alpha = wrap_pi(alpha_eff);
    let abs_a = alpha.abs();
    let alpha_stall = (peak / a0).clamp(0.18, 0.45);
    let stall = if abs_a <= alpha_stall {
        0.0
    } else {
        let s = ((abs_a - alpha_stall) / STALL_BLEND_RAD).clamp(0.0, 1.0);
        s * s * (3.0 - 2.0 * s)
    };
    let cl_lin = (a0 * alpha).clamp(-peak, peak);
    let cl_plate = FLAT_PLATE_CL * (2.0 * alpha).sin();
    let cl = cl_lin * (1.0 - stall) + cl_plate * stall;
    let cd_ind = (cl * cl) / (PI * e * ar);
    let sin_a = alpha.sin();
    let cd_stall = stall * FLAT_PLATE_CD * sin_a * sin_a;
    // 倒流（|alpha| > 90°）时钝后缘额外产生压差阻力，且阻力系数始终严格为正。
    let cd_rev = if abs_a > PI * 0.5 { 0.06 } else { 0.0 };
    FoilCoeffs {
        cl,
        cd: (FOIL_CD0 + cd_ind + cd_stall + cd_rev).max(0.0),
        stall,
    }
}

/// 失速速度 `V_s = sqrt(2 * W / (rho_air * S_main * C_Lmax))`。
#[must_use]
pub fn stall_speed(weight: f32, rho_air: f32, main_wing_area: f32, cl_max: f32) -> Option<f32> {
    let denom = rho_air * main_wing_area * cl_max;
    if !weight.is_finite() || !denom.is_finite() || weight <= 0.0 || denom <= 0.0 {
        return None;
    }
    Some((2.0 * weight / denom).sqrt())
}

/// 离地参考速度 `V_LOF = 1.1 * V_s`。
#[must_use]
pub fn takeoff_speed(weight: f32, rho_air: f32, main_wing_area: f32, cl_max: f32) -> Option<f32> {
    stall_speed(weight, rho_air, main_wing_area, cl_max).map(|vs| vs * 1.1)
}

fn wrap_pi(mut a: f32) -> f32 {
    if !a.is_finite() {
        return 0.0;
    }
    while a > PI {
        a -= 2.0 * PI;
    }
    while a < -PI {
        a += 2.0 * PI;
    }
    a
}

fn span_ar(xs: &mut [f32], fallback: f32) -> f32 {
    if xs.is_empty() {
        return fallback;
    }
    let (mut lo, mut hi) = (xs[0], xs[0]);
    for &x in xs.iter() {
        lo = lo.min(x);
        hi = hi.max(x);
    }
    let span = (hi - lo + 1.0).max(1.0);
    let area = xs.len() as f32;
    (span * span / area).clamp(AR_MIN, AR_MAX)
}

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
