//! 受力结算结构、作用点力矩累计、权威验权表与只读查询辅助函数。
use crate::contact::{solve_contact, ContactInput};
use crate::math::cross;
use crate::requests::ForceAuthority;
use crate::{ContactResult, FrameSample, GravityField, GravitySample, PhysicsError};
use std::collections::{BTreeMap, BTreeSet};

/// 单条已生效冲量或持续力积分片段的作用明细。
#[derive(Clone, Debug, PartialEq)]
pub struct AppliedImpulse {
    /// 调用方包标识。
    pub caller_pack: String,
    /// 幂等操作序号。
    pub op_seq: u64,
    /// 随体坐标下的作用点（格）；`None` 表示质心。
    pub at_local: Option<[f64; 3]>,
    /// 本片段施加的线冲量（质量 × 格/秒）。
    pub impulse_local: [f64; 3],
    /// 本片段产生的右手系角冲量 `r × J`（质量 × 格²/秒）；质心作用时为零。
    pub torque_local: [f64; 3],
}

/// 单个目标在一次物理步内的受力结算结果。
#[derive(Clone, Debug, PartialEq)]
pub struct ForceSettlement {
    /// 目标物体标识。
    pub target_id: u64,
    /// 本步合计施加的线冲量（质量 × 格/秒）。
    pub impulse_local: [f64; 3],
    /// 本步合计产生的右手系角冲量 `Σ (r × J)`（质量 × 格²/秒）。
    pub torque_local: [f64; 3],
    /// 本步产生的速度增量（格/秒），等于 `impulse_local / mass`。
    pub delta_vel_local: [f64; 3],
    /// 本步实际生效的作用明细（含作用点与单笔力矩），按结算顺序排列。
    pub applied_impulses: Vec<AppliedImpulse>,
    /// 本步实际生效的操作键 `(caller_pack, op_seq)`，按结算顺序排列。
    pub applied_ops: Vec<(String, u64)>,
    /// 结算时因无权限或目标失效被拒的操作 `(caller_pack, op_seq, error)`。
    pub rejected: Vec<(String, u64, PhysicsError)>,
}

pub(crate) fn apply_impulse(
    by_target: &mut BTreeMap<u64, ForceSettlement>,
    authority: &dyn ForceAuthority,
    target_id: u64,
    caller_pack: &str,
    op_seq: u64,
    at_local: Option<[f64; 3]>,
    impulse: [f64; 3],
) {
    let entry = by_target
        .entry(target_id)
        .or_insert_with(|| ForceSettlement {
            target_id,
            impulse_local: [0.0; 3],
            torque_local: [0.0; 3],
            delta_vel_local: [0.0; 3],
            applied_impulses: Vec::new(),
            applied_ops: Vec::new(),
            rejected: Vec::new(),
        });
    let Some(mass) = authority.authorize_and_mass(target_id, caller_pack) else {
        entry.rejected.push((
            caller_pack.to_owned(),
            op_seq,
            PhysicsError::PermissionDeniedOrStale(target_id),
        ));
        return;
    };
    let torque = at_local.map_or([0.0; 3], |r| cross(r, impulse));
    for (((imp, trq), dv), (&add_imp, &add_trq)) in entry
        .impulse_local
        .iter_mut()
        .zip(&mut entry.torque_local)
        .zip(&mut entry.delta_vel_local)
        .zip(impulse.iter().zip(&torque))
    {
        *imp += add_imp;
        *trq += add_trq;
        *dv += add_imp / mass;
    }
    entry.applied_impulses.push(AppliedImpulse {
        caller_pack: caller_pack.to_owned(),
        op_seq,
        at_local,
        impulse_local: impulse,
        torque_local: torque,
    });
    entry.applied_ops.push((caller_pack.to_owned(), op_seq));
}

pub(crate) fn validate_common(
    caller_pack: &str,
    at_local: Option<[f32; 3]>,
    vec: [f32; 3],
) -> Result<(), PhysicsError> {
    if caller_pack.is_empty() || caller_pack.trim() != caller_pack {
        return Err(PhysicsError::InvalidValue(
            "调用方包标识不能为空或包含首尾空白".into(),
        ));
    }
    if let Some(p) = at_local {
        if !p.iter().all(|c| c.is_finite()) {
            return Err(PhysicsError::InvalidValue("作用点包含非有限数值".into()));
        }
    }
    if !vec.iter().all(|c| c.is_finite()) {
        return Err(PhysicsError::InvalidValue("受力向量包含非有限数值".into()));
    }
    Ok(())
}

/// 目标物体在权威验权表中的状态记录。
#[derive(Clone, Debug, PartialEq)]
pub struct TargetEntry {
    /// 物体质量（正有限值）。
    pub mass: f64,
    /// 目标当前是否有效（未销毁、未卸载失效）。
    pub alive: bool,
    /// 允许施力的包白名单；`None` 表示允许任何已校验的包。
    pub allowed_packs: Option<BTreeSet<String>>,
}

/// 简单的内存权威目标表，供测试与宿主适配器直接复用。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TargetTable {
    entries: BTreeMap<u64, TargetEntry>,
}

impl TargetTable {
    /// 创建空目标表。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 登记或更新一个目标物体。
    ///
    /// # Errors
    ///
    /// 质量非正或非有限时返回 [`PhysicsError::InvalidValue`]。
    pub fn register(
        &mut self,
        target_id: u64,
        mass: f64,
        allowed_packs: Option<BTreeSet<String>>,
    ) -> Result<(), PhysicsError> {
        if !mass.is_finite() || mass <= 0.0 {
            return Err(PhysicsError::InvalidValue("目标质量必须为正有限值".into()));
        }
        self.entries.insert(
            target_id,
            TargetEntry {
                mass,
                alive: true,
                allowed_packs,
            },
        );
        Ok(())
    }

    /// 标记目标是否存活/有效（失效后后续施力与未结算请求都会被拒绝）。
    pub fn set_alive(&mut self, target_id: u64, alive: bool) {
        if let Some(entry) = self.entries.get_mut(&target_id) {
            entry.alive = alive;
        }
    }

    /// 移除目标记录。
    pub fn remove(&mut self, target_id: u64) -> Option<TargetEntry> {
        self.entries.remove(&target_id)
    }
}

impl ForceAuthority for TargetTable {
    fn authorize_and_mass(&self, target_id: u64, caller_pack: &str) -> Option<f64> {
        let entry = self.entries.get(&target_id)?;
        if !entry.alive || !entry.mass.is_finite() || entry.mass <= 0.0 {
            return None;
        }
        if let Some(ref allowed) = entry.allowed_packs {
            if !allowed.contains(caller_pack) {
                return None;
            }
        }
        Some(entry.mass)
    }
}

/// 只读查询指定 `(维度, 位置, 游戏时刻)` 处的局部重力样本。
#[must_use]
pub fn query_gravity(
    field: &dyn GravityField,
    dim: &str,
    pos: [f64; 3],
    time_ms: u64,
) -> GravitySample {
    field.sample(dim, pos, time_ms)
}

/// 只读校验并返回参考系样本快照。
///
/// # Errors
///
/// 样本含非有限分量时返回 [`PhysicsError::InvalidValue`]。
pub fn query_frame_sample(sample: &FrameSample) -> Result<FrameSample, PhysicsError> {
    sample.validate()?;
    Ok(*sample)
}

/// 只读查询单个接触步的库仑摩擦与分离结果。
///
/// # Errors
///
/// 输入含非法值时返回 [`PhysicsError::InvalidValue`]。
pub fn query_contact(input: &ContactInput) -> Result<ContactResult, PhysicsError> {
    solve_contact(input)
}
