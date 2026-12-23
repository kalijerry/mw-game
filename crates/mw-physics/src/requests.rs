//! 权威受力请求队列与幂等结算器。
//!
//! 遵循决策 0011 第六节：
//! - 模组不能直接覆写其他对象位姿，所有 [`ForceRequest`] 经权威世界验权后入队。
//! - 一次性 `Impulse` 按 `(caller_pack, op_seq)` 去重，重复重发不再叠加。
//! - 持续 `Force` 按 `(caller_pack, op_seq)` 去重，仅在 `[start_ms, expires_at_ms)` 内生效。
//! - 结算顺序严格按 `(time_ms, source_order, op_seq)` 稳定排序，与调度分段方式无关。
//! - 非质心作用点 `at_local` 完整保留至结算输出并累计右手系力矩冲量 `r × J`。
use crate::requests_support::{apply_impulse, validate_common, ForceSettlement};
use crate::{ForceRequest, PhysicsError};
use std::collections::{BTreeMap, BTreeSet};

/// 权威世界的施力权限与目标质量查询接口。
pub trait ForceAuthority {
    /// 返回目标物体当前质量（正有限值）；若调用方无权施力或目标已失效则返回 `None`。
    fn authorize_and_mass(&self, target_id: u64, caller_pack: &str) -> Option<f64>;
}

#[derive(Clone, Debug)]
struct QueuedImpulse {
    time_ms: u64,
    source_order: u64,
    op_seq: u64,
    target_id: u64,
    caller_pack: String,
    at_local: Option<[f64; 3]>,
    impulse_local: [f64; 3],
}

#[derive(Clone, Debug)]
struct ActiveForce {
    start_ms: u64,
    expires_at_ms: u64,
    source_order: u64,
    op_seq: u64,
    target_id: u64,
    caller_pack: String,
    at_local: Option<[f64; 3]>,
    force_local: [f64; 3],
}

/// 权威受力请求队列：负责验权、幂等去重、有效期裁剪与稳定排序结算。
#[derive(Clone, Debug, Default)]
pub struct ForceQueue {
    seen_impulses: BTreeSet<(String, u64)>,
    seen_forces: BTreeSet<(String, u64)>,
    pending_impulses: Vec<QueuedImpulse>,
    active_forces: Vec<ActiveForce>,
}

impl ForceQueue {
    /// 创建空请求队列。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 提交一条受力请求。首次接收入队返回 `Ok(true)`，幂等重发忽略并返回 `Ok(false)`。
    ///
    /// # Errors
    ///
    /// 字段非法返回 [`PhysicsError::InvalidValue`]；无权限或目标失效返回
    /// [`PhysicsError::PermissionDeniedOrStale`]。
    pub fn submit(
        &mut self,
        time_ms: u64,
        source_order: u64,
        request: ForceRequest,
        authority: &dyn ForceAuthority,
    ) -> Result<bool, PhysicsError> {
        match request {
            ForceRequest::Impulse {
                target_id,
                caller_pack,
                op_seq,
                at_local,
                impulse_local,
            } => {
                validate_common(&caller_pack, at_local, impulse_local)?;
                if authority
                    .authorize_and_mass(target_id, &caller_pack)
                    .is_none()
                {
                    return Err(PhysicsError::PermissionDeniedOrStale(target_id));
                }
                if !self.seen_impulses.insert((caller_pack.clone(), op_seq)) {
                    return Ok(false);
                }
                self.pending_impulses.push(QueuedImpulse {
                    time_ms,
                    source_order,
                    op_seq,
                    target_id,
                    caller_pack,
                    at_local: at_local.map(|p| p.map(f64::from)),
                    impulse_local: impulse_local.map(f64::from),
                });
                Ok(true)
            }
            ForceRequest::Force {
                target_id,
                caller_pack,
                op_seq,
                start_ms,
                expires_at_ms,
                at_local,
                force_local,
            } => {
                validate_common(&caller_pack, at_local, force_local)?;
                if expires_at_ms <= start_ms {
                    return Err(PhysicsError::InvalidValue(
                        "持续力有效期必须满足 expires_at_ms > start_ms".into(),
                    ));
                }
                if authority
                    .authorize_and_mass(target_id, &caller_pack)
                    .is_none()
                {
                    return Err(PhysicsError::PermissionDeniedOrStale(target_id));
                }
                if !self.seen_forces.insert((caller_pack.clone(), op_seq)) {
                    return Ok(false);
                }
                self.active_forces.push(ActiveForce {
                    start_ms,
                    expires_at_ms,
                    source_order,
                    op_seq,
                    target_id,
                    caller_pack,
                    at_local: at_local.map(|p| p.map(f64::from)),
                    force_local: force_local.map(f64::from),
                });
                Ok(true)
            }
        }
    }

    /// 结算半开时间区间 `[step_start_s, step_end_s)`（秒）内的冲量与持续力。
    ///
    /// 冲量按 `(time_ms, source_order, op_seq)` 排序后结算，并在结算前二次验权；
    /// 持续力按与 `[start_ms / 1000, expires_at_ms / 1000)` 的重叠时长积分，
    /// 保证不同调度分段得到一致的总冲量、力矩冲量与速度增量。
    ///
    /// # Errors
    ///
    /// 区间非有限或逆序时返回 [`PhysicsError::InvalidValue`]。
    pub fn settle_interval(
        &mut self,
        step_start_s: f64,
        step_end_s: f64,
        authority: &dyn ForceAuthority,
    ) -> Result<Vec<ForceSettlement>, PhysicsError> {
        if !step_start_s.is_finite()
            || !step_end_s.is_finite()
            || step_start_s < 0.0
            || step_end_s < step_start_s
        {
            return Err(PhysicsError::InvalidValue(
                "结算区间必须为非负有限值且满足 step_end_s >= step_start_s".into(),
            ));
        }
        let mut by_target: BTreeMap<u64, ForceSettlement> = BTreeMap::new();
        self.pending_impulses.sort_by(|a, b| {
            (a.time_ms, a.source_order, a.op_seq).cmp(&(b.time_ms, b.source_order, b.op_seq))
        });
        let mut kept_impulses = Vec::new();
        for item in self.pending_impulses.drain(..) {
            let t_s = item.time_ms as f64 / 1000.0;
            if t_s < step_end_s || (step_end_s == step_start_s && t_s == step_start_s) {
                apply_impulse(
                    &mut by_target,
                    authority,
                    item.target_id,
                    &item.caller_pack,
                    item.op_seq,
                    item.at_local,
                    item.impulse_local,
                );
            } else {
                kept_impulses.push(item);
            }
        }
        self.pending_impulses = kept_impulses;

        self.active_forces.sort_by(|a, b| {
            (a.start_ms, a.source_order, a.op_seq).cmp(&(b.start_ms, b.source_order, b.op_seq))
        });
        let mut kept_forces = Vec::new();
        for f in self.active_forces.drain(..) {
            let start_s = f.start_ms as f64 / 1000.0;
            let exp_s = f.expires_at_ms as f64 / 1000.0;
            let overlap = (step_end_s.min(exp_s) - step_start_s.max(start_s)).max(0.0);
            if overlap > 0.0 {
                let impulse = [
                    f.force_local[0] * overlap,
                    f.force_local[1] * overlap,
                    f.force_local[2] * overlap,
                ];
                apply_impulse(
                    &mut by_target,
                    authority,
                    f.target_id,
                    &f.caller_pack,
                    f.op_seq,
                    f.at_local,
                    impulse,
                );
            }
            if step_end_s < exp_s {
                kept_forces.push(f);
            }
        }
        self.active_forces = kept_forces;
        Ok(by_target.into_values().collect())
    }

    /// 待结算的一次性冲量数。
    #[must_use]
    pub fn pending_impulse_count(&self) -> usize {
        self.pending_impulses.len()
    }

    /// 当前活跃（未到期）的持续力数。
    #[must_use]
    pub fn active_force_count(&self) -> usize {
        self.active_forces.len()
    }
}
