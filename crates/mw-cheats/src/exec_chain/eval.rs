//! `/execute` 子句链确定性求值器与宿主适配器契约。

use super::{
    EntityRef, ExecBudget, ExecClause, ExecCondition, ExecContext, ExecError, ExecOutcome,
    StoreMode, StoreTarget,
};

/// `/execute` 宿主适配器。
pub trait ExecHost {
    /// 按选择器或实体标识返回匹配实体列表（调用方应保证确定性顺序）。
    fn resolve_entities(
        &mut self,
        ctx: &ExecContext,
        selector: &str,
    ) -> Result<Vec<EntityRef>, ExecError>;

    /// 判断条件在当前上下文下是否成立。
    fn test_condition(
        &mut self,
        ctx: &ExecContext,
        cond: &ExecCondition,
    ) -> Result<bool, ExecError>;

    /// 将 `store` 结果写入目标。
    fn store_value(
        &mut self,
        ctx: &ExecContext,
        target: &StoreTarget,
        value: i64,
    ) -> Result<(), ExecError>;

    /// 在当前上下文下执行 `run` 末端指令。
    fn run_command(&mut self, ctx: &ExecContext, command: &str) -> Result<(bool, i64), ExecError>;
}

/// 一条待求值的 `/execute` 子句链。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExecChain {
    /// 有序子句列表。
    pub clauses: Vec<ExecClause>,
}

struct EvalState {
    budget: ExecBudget,
    steps: usize,
    max_depth_seen: usize,
}

impl EvalState {
    fn step(&mut self, depth: usize) -> Result<(), ExecError> {
        if depth > self.budget.max_depth {
            return Err(ExecError::MaxDepthExceeded {
                limit: self.budget.max_depth,
            });
        }
        self.max_depth_seen = self.max_depth_seen.max(depth);
        self.steps = self.steps.saturating_add(1);
        if self.steps > self.budget.max_steps {
            return Err(ExecError::StepBudgetExceeded {
                limit: self.budget.max_steps,
            });
        }
        Ok(())
    }
}

impl ExecChain {
    /// 使用给定子句序列构建执行链。
    #[must_use]
    pub fn new(clauses: Vec<ExecClause>) -> Self {
        Self { clauses }
    }

    /// 在给定根上下文与预算限制下确定性求值整条子句链。
    pub fn execute(
        &self,
        root: &ExecContext,
        host: &mut impl ExecHost,
        budget: ExecBudget,
    ) -> Result<ExecOutcome, ExecError> {
        let mut state = EvalState {
            budget,
            steps: 0,
            max_depth_seen: 0,
        };
        let mut out = eval_slice(&self.clauses, root, host, &mut state, 1)?;
        out.steps_used = state.steps;
        out.max_depth_seen = state.max_depth_seen;
        Ok(out)
    }
}

fn eval_slice(
    clauses: &[ExecClause],
    ctx: &ExecContext,
    host: &mut impl ExecHost,
    state: &mut EvalState,
    depth: usize,
) -> Result<ExecOutcome, ExecError> {
    state.step(depth)?;
    let Some((first, rest)) = clauses.split_first() else {
        return Ok(ExecOutcome {
            success: true,
            value: 1,
            ..ExecOutcome::default()
        });
    };

    match first {
        ExecClause::As(sel) => {
            let entities = host.resolve_entities(ctx, sel)?;
            let mut acc = ExecOutcome::default();
            for ent in entities {
                let mut next = ctx.clone();
                next.executor = ent.id;
                let sub = eval_slice(rest, &next, host, state, depth + 1)?;
                acc.success |= sub.success;
                acc.value = acc.value.saturating_add(sub.value);
                acc.invocations += sub.invocations;
            }
            Ok(acc)
        }
        ExecClause::At(sel) => {
            let entities = host.resolve_entities(ctx, sel)?;
            let mut acc = ExecOutcome::default();
            for ent in entities {
                let mut next = ctx.clone();
                next.pos = ent.pos;
                next.yaw_deg = ent.yaw_deg;
                next.pitch_deg = ent.pitch_deg;
                next.dimension = ent.dimension;
                let sub = eval_slice(rest, &next, host, state, depth + 1)?;
                acc.success |= sub.success;
                acc.value = acc.value.saturating_add(sub.value);
                acc.invocations += sub.invocations;
            }
            Ok(acc)
        }
        ExecClause::Positioned(pos) => {
            let mut next = ctx.clone();
            next.pos = *pos;
            eval_slice(rest, &next, host, state, depth + 1)
        }
        ExecClause::PositionedOffset(delta) => {
            let mut next = ctx.clone();
            for (axis, offset) in next.pos.iter_mut().zip(delta) {
                *axis = axis
                    .checked_add(*offset)
                    .ok_or_else(|| ExecError::InvalidClause("coordinate overflow".to_owned()))?;
            }
            eval_slice(rest, &next, host, state, depth + 1)
        }
        ExecClause::Rotated { yaw_deg, pitch_deg } => {
            if !yaw_deg.is_finite() || !pitch_deg.is_finite() {
                return Err(ExecError::InvalidClause("non-finite rotation".to_owned()));
            }
            let mut next = ctx.clone();
            next.yaw_deg = *yaw_deg;
            next.pitch_deg = *pitch_deg;
            eval_slice(rest, &next, host, state, depth + 1)
        }
        ExecClause::Facing(target) => {
            let mut next = ctx.clone();
            next.face_toward(*target);
            eval_slice(rest, &next, host, state, depth + 1)
        }
        ExecClause::In(dim) => {
            let mut next = ctx.clone();
            next.dimension = dim.clone();
            eval_slice(rest, &next, host, state, depth + 1)
        }
        ExecClause::If(cond) => {
            if !host.test_condition(ctx, cond)? {
                return Ok(ExecOutcome::default());
            }
            eval_slice(rest, ctx, host, state, depth + 1)
        }
        ExecClause::Unless(cond) => {
            if host.test_condition(ctx, cond)? {
                return Ok(ExecOutcome::default());
            }
            eval_slice(rest, ctx, host, state, depth + 1)
        }
        ExecClause::Store { mode, target } => {
            let sub = eval_slice(rest, ctx, host, state, depth + 1)?;
            let stored = match mode {
                StoreMode::Result => sub.value,
                StoreMode::Success => i64::from(sub.success),
            };
            host.store_value(ctx, target, stored)?;
            Ok(sub)
        }
        ExecClause::Run(cmd) => {
            let (success, value) = host.run_command(ctx, cmd)?;
            Ok(ExecOutcome {
                success,
                value,
                invocations: 1,
                ..ExecOutcome::default()
            })
        }
    }
}
