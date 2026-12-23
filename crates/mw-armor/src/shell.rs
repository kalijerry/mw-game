//! 炮弹与外部威胁描述及局部正交载荷分解（S06 / #3581）。
//!
//! 保留载具局部作用点 `at_local` 与局部冲量 `impulse_local`，以便直接对接
//! `mw-physics` 偏心冲量力矩输出。所有计算仅使用受限 IEEE-754 基础浮点运算。
use crate::config::ArmorTuning;
use crate::state::ArmorState;
use crate::topology::ArmorTopology;
use crate::types::{LocalCell, StripAxis, StripInfo};

/// 作用于载具装甲的威胁类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellKind {
    /// 穿甲弹（集中法向冲量与斜置切向分量）。
    Ap,
    /// 高爆弹（多格分布超压法向力）。
    He,
    /// 掠射或水下冲击波（切向剪切载荷）。
    Shock,
}

/// 载具局部坐标下的待结算命中载荷描述。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShellImpact {
    /// 威胁类别。
    pub kind: ShellKind,
    /// 载具局部射线起点。
    pub ray_origin: [f32; 3],
    /// 载具局部入射方向向量（由调用方或内部归一化）。
    pub ray_dir: [f32; 3],
    /// 冲量幅值。
    pub impulse_mag: f32,
    /// 侵彻能力（格等效基准厚度）。
    pub penetration: f32,
    /// 爆炸/超压影响半径（格）。
    pub blast_radius: f32,
    /// 接触持续时间提示（秒，按 [`ArmorTuning`] 截断）。
    pub contact_duration_s: f32,
}

/// 冲量正交分解的局部作用点与基底信息。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImpulseBasis {
    /// 作用格。
    pub cell: LocalCell,
    /// 载具局部精确作用点。
    pub at_local: [f32; 3],
    /// 载具局部质心位置。
    pub center_of_mass: [f32; 3],
    /// 所属条带主轴。
    pub axis: StripAxis,
    /// 板材基向单位法线。
    pub normal: [i8; 3],
}

/// 载荷按条带局部正交基底 `(u, v, n)` 与偏心矩分解后的结果。
///
/// 基底遵循右手系约定：`u` 为条带主轴，`n` 为归一化板面法线，`v = n × u`，
/// 满足 `u × v = n`。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DecomposedLoad {
    /// 作用格。
    pub cell: LocalCell,
    /// 载具局部精确作用点。
    pub at_local: [f32; 3],
    /// 载具局部冲量向量 `J`。
    pub impulse_local: [f32; 3],
    /// 沿条轴冲量分量 `J_u`。
    pub impulse_u: f32,
    /// 跨条轴冲量分量 `J_v`。
    pub impulse_v: f32,
    /// 板法向冲量分量 `J_n`。
    pub impulse_n: f32,
    /// 相对质心的角冲量 `L_imp = r × J`。
    pub angular_impulse: [f32; 3],
    /// 等效瞬态力 `F = J / tau`。
    pub force_local: [f32; 3],
    /// 等效瞬态力矩 `M = r × F`。
    pub torque_local: [f32; 3],
}

/// 命中后用于生成局部载荷清单的内部上下文。
pub(crate) struct LoadRequest<'a> {
    pub(crate) impact: &'a ShellImpact,
    pub(crate) dir: [f32; 3],
    pub(crate) cell: LocalCell,
    pub(crate) at_local: [f32; 3],
    pub(crate) hit_normal: [f32; 3],
    pub(crate) incidence_cos: f32,
    pub(crate) strip: &'a StripInfo,
    pub(crate) center_of_mass: [f32; 3],
    pub(crate) ricochet: bool,
}

/// 将接触持续时间截断到 `[tuning.min_contact_duration_s, tuning.max_contact_duration_s]`。
///
/// 若输入为 `NaN` 或非正值，回退至最小接触时间下限；若为 `+∞`，截断至上限。
#[must_use]
pub fn clamp_contact_duration(contact_duration_s: f32, tuning: &ArmorTuning) -> f32 {
    let min_tau =
        if tuning.min_contact_duration_s.is_finite() && tuning.min_contact_duration_s > 0.0 {
            tuning.min_contact_duration_s
        } else {
            0.002
        };
    let max_tau =
        if tuning.max_contact_duration_s.is_finite() && tuning.max_contact_duration_s >= min_tau {
            tuning.max_contact_duration_s
        } else {
            min_tau
        };
    if contact_duration_s.is_nan() {
        min_tau
    } else {
        contact_duration_s.max(min_tau).min(max_tau)
    }
}

/// 将局部冲量分解至右手正交基 `(u, v, n)` 并计算角冲量 `L_imp` 与等效瞬态力矩 `M`。
///
/// 若传入向量含非有限值，将对应分量置零以避免 `NaN` 污染下游刚体求解。
#[must_use]
pub fn decompose_impulse(
    basis: ImpulseBasis,
    impulse_local: [f32; 3],
    contact_duration_s: f32,
    tuning: &ArmorTuning,
) -> DecomposedLoad {
    let (impulse, at_local, com) = (
        sanitize3(impulse_local),
        sanitize3(basis.at_local),
        sanitize3(basis.center_of_mass),
    );
    let u = unit_i8_vec(basis.axis.unit_vec());
    let n = normalize3(unit_i8_vec(basis.normal)).unwrap_or([0.0, 0.0, 0.0]);
    let v = cross3(n, u);
    let lever_arm = sub3(at_local, com);
    let tau = clamp_contact_duration(contact_duration_s, tuning);
    let force_local = scale3(impulse, 1.0 / tau);
    DecomposedLoad {
        cell: basis.cell,
        at_local,
        impulse_local: impulse,
        impulse_u: dot3(impulse, u),
        impulse_v: dot3(impulse, v),
        impulse_n: dot3(impulse, n),
        angular_impulse: cross3(lever_arm, impulse),
        force_local,
        torque_local: cross3(lever_arm, force_local),
    }
}

pub(crate) fn build_loads(
    req: &LoadRequest<'_>,
    weighted: &[(LocalCell, f32)],
    topology: &ArmorTopology,
    state: &ArmorState,
    tuning: &ArmorTuning,
) -> Vec<DecomposedLoad> {
    if matches!(req.impact.kind, ShellKind::Ap) {
        let impulse = if req.ricochet {
            let mag = req.impact.impulse_mag
                * req.incidence_cos
                * (1.0 + req.strip.armor_def.ricochet_restitution);
            scale3(req.hit_normal, -mag)
        } else {
            scale3(req.dir, req.impact.impulse_mag)
        };
        let basis = ImpulseBasis {
            cell: req.cell,
            at_local: req.at_local,
            center_of_mass: req.center_of_mass,
            axis: req.strip.axis,
            normal: req.strip.plate_normal,
        };
        return vec![decompose_impulse(
            basis,
            impulse,
            req.impact.contact_duration_s,
            tuning,
        )];
    }

    let tang = sub3(
        req.dir,
        scale3(req.hit_normal, dot3(req.dir, req.hit_normal)),
    );
    let shear_dir = normalize3(tang).unwrap_or_else(|| unit_i8_vec(req.strip.axis.unit_vec()));
    weighted
        .iter()
        .copied()
        .filter_map(|(cell, weight)| {
            let strip = topology.strip(topology.strip_at(cell)?)?;
            let cell_n = surface_normal(cell, strip.plate_normal, state);
            let c_pos = cell_center(cell);
            let dir = if matches!(req.impact.kind, ShellKind::He) {
                if cell == req.cell {
                    scale3(req.hit_normal, -1.0)
                } else if dot3(sub3(c_pos, req.at_local), cell_n) >= 0.0 {
                    cell_n
                } else {
                    scale3(cell_n, -1.0)
                }
            } else {
                let proj = sub3(shear_dir, scale3(cell_n, dot3(shear_dir, cell_n)));
                normalize3(proj).unwrap_or_else(|| unit_i8_vec(strip.axis.unit_vec()))
            };
            let at_local = if cell == req.cell {
                req.at_local
            } else {
                c_pos
            };
            let basis = ImpulseBasis {
                cell,
                at_local,
                center_of_mass: req.center_of_mass,
                axis: strip.axis,
                normal: strip.plate_normal,
            };
            let impulse = scale3(dir, req.impact.impulse_mag * weight);
            Some(decompose_impulse(
                basis,
                impulse,
                req.impact.contact_duration_s,
                tuning,
            ))
        })
        .collect()
}

pub(crate) fn unit_i8_vec(v: [i8; 3]) -> [f32; 3] {
    [f32::from(v[0]), f32::from(v[1]), f32::from(v[2])]
}

pub(crate) fn cell_center(cell: LocalCell) -> [f32; 3] {
    [
        cell[0] as f32 + 0.5,
        cell[1] as f32 + 0.5,
        cell[2] as f32 + 0.5,
    ]
}

pub(crate) fn surface_normal(
    cell: LocalCell,
    plate_normal: [i8; 3],
    state: &ArmorState,
) -> [f32; 3] {
    state
        .normal_offset(cell)
        .and_then(normalize3)
        .or_else(|| normalize3(unit_i8_vec(plate_normal)))
        .unwrap_or([0.0, 1.0, 0.0])
}

pub(crate) fn is_finite3(v: [f32; 3]) -> bool {
    v[0].is_finite() && v[1].is_finite() && v[2].is_finite()
}

fn sanitize3(v: [f32; 3]) -> [f32; 3] {
    if is_finite3(v) {
        v
    } else {
        [0.0; 3]
    }
}

pub(crate) fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(crate) fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn scale3(a: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}

pub(crate) fn length3(a: [f32; 3]) -> f32 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

pub(crate) fn normalize3(a: [f32; 3]) -> Option<[f32; 3]> {
    let len = is_finite3(a).then(|| length3(a))?;
    (len.is_finite() && len > 1e-12).then(|| scale3(a, 1.0 / len))
}
