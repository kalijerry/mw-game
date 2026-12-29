//! 防卡顿节拍调度器：固定游戏拍周期、空闲自动降频、单次吞吐上限与执行统计。

use super::rule::{validate_ruleset, CargoKind, RuleError, RuleSet, TargetSpec, TransferRule};
use mw_filter::Rule;

/// 某目标标签当前的库存与槽位占用快照。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TargetState {
    /// 目标内当前匹配该规则过滤条件的货物数量。
    pub current_stock: u32,
    /// 目标当前已占用的槽位数（流体可填 0）。
    pub occupied_slots: u32,
    /// 单个槽位的容量（例如物品每格 64、流体每桶 1000；最小按 1 计）。
    pub units_per_slot: u32,
}

/// 计算目标在 `max_stock` 与 `slot_cap` 双重约束下最多还能接收的数量。
pub fn compute_target_room(spec: &TargetSpec, state: TargetState) -> u32 {
    let mut room = u32::MAX;
    if let Some(max_stock) = spec.max_stock {
        room = room.min(max_stock.saturating_sub(state.current_stock));
    }
    if let Some(slot_cap) = spec.slot_cap {
        let unit = state.units_per_slot.max(1);
        let slot_room = slot_cap
            .saturating_sub(state.occupied_slots)
            .saturating_mul(unit);
        room = room.min(slot_room);
    }
    room
}

/// 编排器向宿主查询与执行批量搬运的抽象端口。
pub trait TransferPort {
    /// 查询源标签下匹配过滤条件的可搬运总量。
    fn source_available(&self, label: &str, cargo: CargoKind, filter: Option<&Rule>) -> u32;

    /// 查询目标标签当前的库存与槽位占用状态。
    fn target_state(&self, label: &str, cargo: CargoKind, filter: Option<&Rule>) -> TargetState;

    /// 从源标签向目标标签搬运最多 `amount` 单位匹配货物，返回实际成功搬运的数量。
    fn transfer(
        &mut self,
        from: &str,
        to: &str,
        cargo: CargoKind,
        filter: Option<&Rule>,
        amount: u32,
    ) -> u32;
}

/// 单条规则的运行统计，用于定位空转或拥塞。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RuleStats {
    /// 总执行次数。
    pub runs: u64,
    /// 空转次数（源无盈余或无可搬运且未发生拥塞）。
    pub idle_runs: u64,
    /// 拥塞次数（源有盈余，但目标受上限/优先级容量限制导致未能搬完）。
    pub congested_runs: u64,
    /// 累计成功搬运数量。
    pub moved_units: u64,
    /// 最近一次执行搬运的数量。
    pub last_moved: u32,
    /// 最近一次执行时的游戏拍。
    pub last_run_tick: Option<u64>,
    /// 当前空闲降频倍率（1 表示基础周期）。
    pub current_backoff: u32,
}

#[derive(Clone, Debug)]
struct RuleState {
    next_due_tick: u64,
    idle_streak: u32,
    backoff_mult: u32,
    stats: RuleStats,
}

/// 单次推进节拍的执行报告。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TickReport {
    /// 本次推进的目标游戏拍。
    pub tick: u64,
    /// 本次实际执行的规则条数。
    pub executed_rules: u32,
    /// 本次累计搬运的总数量。
    pub moved_units: u64,
    /// 是否因达到单拍规则预算而将剩余到点规则顺延到下一拍。
    pub budget_exhausted: bool,
}

/// 物流规则编排器运行时。
#[derive(Clone, Debug)]
pub struct Orchestrator {
    ruleset: RuleSet,
    states: Vec<RuleState>,
}

impl Orchestrator {
    /// 校验规则集并创建编排器；所有规则初始到期时刻为第 0 拍。
    pub fn new(ruleset: RuleSet) -> Result<Self, RuleError> {
        validate_ruleset(&ruleset)?;
        let states = (0..ruleset.rules.len())
            .map(|_| RuleState {
                next_due_tick: 0,
                idle_streak: 0,
                backoff_mult: 1,
                stats: RuleStats {
                    current_backoff: 1,
                    ..RuleStats::default()
                },
            })
            .collect();
        Ok(Self { ruleset, states })
    }

    /// 返回当前规则集只读引用。
    pub fn ruleset(&self) -> &RuleSet {
        &self.ruleset
    }

    /// 按规则键查询运行统计。
    pub fn stats(&self, rule_id: &str) -> Option<&RuleStats> {
        let idx = self.ruleset.rules.iter().position(|r| r.id == rule_id)?;
        Some(&self.states[idx].stats)
    }

    /// 按规则顺序返回全部规则及其统计。
    pub fn all_stats(&self) -> impl Iterator<Item = (&str, &RuleStats)> {
        self.ruleset
            .rules
            .iter()
            .zip(&self.states)
            .map(|(r, s)| (r.id.as_str(), &s.stats))
    }

    /// 返回某条规则当前的有效调度周期（基础周期 × 降频倍率）。
    pub fn effective_interval(&self, rule_id: &str) -> Option<u64> {
        let idx = self.ruleset.rules.iter().position(|r| r.id == rule_id)?;
        Some(self.ruleset.rules[idx].interval_ticks * u64::from(self.states[idx].backoff_mult))
    }

    /// 推进到指定游戏拍 `now_tick`，按到期时刻顺序执行规则。
    ///
    /// `max_rules` 限制本次最多执行的规则条数以防卡顿；超出预算的规则顺延至下次调用。
    pub fn advance_to(
        &mut self,
        now_tick: u64,
        port: &mut dyn TransferPort,
        max_rules: u32,
    ) -> TickReport {
        let mut report = TickReport {
            tick: now_tick,
            executed_rules: 0,
            moved_units: 0,
            budget_exhausted: false,
        };
        loop {
            let next = self
                .ruleset
                .rules
                .iter()
                .enumerate()
                .filter(|(_, r)| r.enabled)
                .map(|(i, _)| (self.states[i].next_due_tick, i))
                .min();
            let Some((due, idx)) = next else {
                break;
            };
            if due > now_tick {
                break;
            }
            if report.executed_rules >= max_rules {
                report.budget_exhausted = true;
                break;
            }
            let rule = &self.ruleset.rules[idx];
            let (moved, congested) = dispatch_rule(rule, port);
            let state = &mut self.states[idx];
            state.stats.runs = state.stats.runs.saturating_add(1);
            state.stats.moved_units = state.stats.moved_units.saturating_add(u64::from(moved));
            state.stats.last_moved = moved;
            state.stats.last_run_tick = Some(now_tick);

            if moved > 0 {
                state.idle_streak = 0;
                state.backoff_mult = 1;
            } else if congested {
                state.stats.congested_runs = state.stats.congested_runs.saturating_add(1);
                state.idle_streak = 0;
            } else {
                state.stats.idle_runs = state.stats.idle_runs.saturating_add(1);
                state.idle_streak = state.idle_streak.saturating_add(1);
                let threshold = rule.idle_threshold.max(1);
                if state.idle_streak >= threshold && state.backoff_mult < rule.max_backoff_mult {
                    state.backoff_mult = state
                        .backoff_mult
                        .saturating_mul(2)
                        .min(rule.max_backoff_mult);
                    state.idle_streak = 0;
                }
            }
            if moved > 0 && congested {
                state.stats.congested_runs = state.stats.congested_runs.saturating_add(1);
            }
            state.stats.current_backoff = state.backoff_mult;
            let interval = rule
                .interval_ticks
                .saturating_mul(u64::from(state.backoff_mult));
            state.next_due_tick = now_tick.saturating_add(interval);

            report.executed_rules = report.executed_rules.saturating_add(1);
            report.moved_units = report.moved_units.saturating_add(u64::from(moved));
        }
        report
    }
}

fn dispatch_rule(rule: &TransferRule, port: &mut dyn TransferPort) -> (u32, bool) {
    let available = port.source_available(&rule.source_label, rule.cargo, rule.filter.as_ref());
    let surplus = available.saturating_sub(rule.source_keep);
    let mut left = surplus.min(rule.batch_limit);
    if left == 0 {
        return (0, false);
    }
    let want = left;
    let mut moved_total = 0u32;
    for target in rule.sorted_targets() {
        if left == 0 {
            break;
        }
        let state = port.target_state(&target.label, rule.cargo, rule.filter.as_ref());
        let room = compute_target_room(target, state);
        if room == 0 {
            continue;
        }
        let attempt = left.min(room);
        let moved = port
            .transfer(
                &rule.source_label,
                &target.label,
                rule.cargo,
                rule.filter.as_ref(),
                attempt,
            )
            .min(attempt);
        moved_total = moved_total.saturating_add(moved);
        left = left.saturating_sub(moved);
    }
    let congested = moved_total < want;
    (moved_total, congested)
}
