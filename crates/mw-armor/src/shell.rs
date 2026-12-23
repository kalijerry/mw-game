//! 炮弹与外部威胁描述及局部正交载荷分解（S06 / #3581 填充实现）。
//!
//! 保留载具局部作用点 `at_local` 与局部冲量 `impulse_local`，以便直接对接
//! `mw-physics` 偏心冲量力矩输出。
use crate::config::ArmorTuning;
use crate::types::{LocalCell, StripAxis};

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

/// 将局部冲量分解至条带正交基并计算角冲量/等效瞬态力矩（待 S06 实现）。
#[must_use]
pub fn decompose_impulse(
    _basis: ImpulseBasis,
    _impulse_local: [f32; 3],
    _contact_duration_s: f32,
    _tuning: &ArmorTuning,
) -> DecomposedLoad {
    todo!("S06 (#3581) 实现局部正交载荷分解与力矩换算")
}
