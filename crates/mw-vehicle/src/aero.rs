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
mod read;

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
