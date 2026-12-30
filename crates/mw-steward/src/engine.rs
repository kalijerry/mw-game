//! 规则执行引擎：维护观测快照、冷却与每日配额，并支持规范化状态编解码。

use crate::{
    observation::Snapshot, validate, Fire, Observation, Recipes, Rule, RuleError, Skip, StepOut,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const DAY: u64 = 86_400_000;
const VERSION: u8 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    rule: Rule,
    last_fire: Option<u64>,
    today: u32,
    reported: bool,
}

impl Record {
    fn valid(&self, now: Option<u64>) -> bool {
        let Some(last) = self.last_fire else {
            return self.today == 0 && !self.reported;
        };
        let Some(now) = now else {
            return false;
        };
        last <= now
            && self.today <= self.rule.daily_budget
            && (self.today > 0) == (last / DAY == now / DAY)
            && u64::from(self.today.saturating_sub(1)) <= (last % DAY) / self.rule.cooldown_ms
            && (!self.reported
                || (self.today == self.rule.daily_budget && now - last >= self.rule.cooldown_ms))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    records: Vec<Record>,
    paused: BTreeSet<u64>,
    bases: BTreeMap<u32, Snapshot>,
    last_step: Option<u64>,
}

/// 规则执行引擎，维护各基地观测快照、拥有者暂停集、冷却时间与每日触发计数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Engine(State);

impl Engine {
    /// 用已通过 [`validate`] 校验的规则集构建引擎；若直接加载用户规则，请改用 [`Engine::try_new`]。
    pub fn new(mut rules: Vec<Rule>) -> Self {
        rules.sort_by_key(|r| r.id);
        let records = rules
            .into_iter()
            .map(|rule| Record {
                rule,
                last_fire: None,
                today: 0,
                reported: false,
            })
            .collect();
        Self(State {
            records,
            paused: BTreeSet::new(),
            bases: BTreeMap::new(),
            last_step: None,
        })
    }

    /// 校验规则约束与配方依赖后构建引擎，失败时返回对应的 [`RuleError`]。
    pub fn try_new(rules: Vec<Rule>, recipes: &dyn Recipes) -> Result<Self, RuleError> {
        let engine = Self::new(rules);
        engine.check(Some(recipes))?;
        Ok(engine)
    }

    /// 将一条观测事件合入指定基地的当前状态快照。
    pub fn observe(&mut self, base: u32, obs: Observation) {
        self.0.bases.entry(base).or_default().apply(obs);
    }

    /// 暂停指定拥有者名下全部规则的触发评估。
    pub fn pause_owner(&mut self, owner: u64) {
        self.0.paused.insert(owner);
    }

    /// 恢复指定拥有者名下规则的触发评估。
    pub fn resume_owner(&mut self, owner: u64) {
        self.0.paused.remove(&owner);
    }

    /// 按给定游戏时间（毫秒）评估一次当前观测快照；早于上次时间时直接返回空结果且不重置每日配额，动作不会回流至本次评估。
    pub fn step(&mut self, now_ms: u64) -> StepOut {
        let mut out = StepOut::default();
        let s = &mut self.0;
        if s.last_step.is_some_and(|t| t > now_ms) {
            return out;
        }
        let new_day = s.last_step.is_some_and(|t| t / DAY != now_ms / DAY);
        s.last_step = Some(now_ms);
        for record in &mut s.records {
            if new_day {
                record.today = 0;
                record.reported = false;
            }
            let r = &record.rule;
            if !r.enabled
                || s.paused.contains(&r.owner)
                || !s.bases.get(&r.base).is_some_and(|base| base.holds(&r.when))
                || record.last_fire.is_some_and(|t| now_ms - t < r.cooldown_ms)
            {
                continue;
            }
            if record.today >= r.daily_budget {
                if !record.reported {
                    out.skipped.push((r.id, Skip::BudgetExhausted));
                    record.reported = true;
                }
                continue;
            }
            record.last_fire = Some(now_ms);
            record.today += 1;
            out.fires.push(Fire {
                rule: r.id,
                base: r.base,
                owner: r.owner,
                actions: r.then.clone(),
            });
        }
        out
    }

    /// 将引擎当前状态编码为带版本号的规范化 JSON 字节序列。
    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = vec![VERSION];
        serde_json::to_writer(&mut bytes, &self.0)
            .expect("writing fixed rule records into a vector");
        bytes
    }

    /// 解码并核对结构约束、时钟一致性与编码规范性；配方依赖须通过 [`Engine::decode_checked`] 复核。
    pub fn decode(b: &[u8]) -> Result<Self, RuleError> {
        let Some((&VERSION, data)) = b.split_first() else {
            return Err(RuleError::InvalidState);
        };
        let state = serde_json::from_slice(data).map_err(|_| RuleError::InvalidState)?;
        let engine = Self(state);
        engine.check(None)?;
        // Reject duplicate map entries and other noncanonical record forms.
        if engine.encode() != b {
            return Err(RuleError::InvalidState);
        }
        Ok(engine)
    }

    /// 解码引擎状态并同时使用给定配方目录复核依赖边与环。
    pub fn decode_checked(b: &[u8], recipes: &dyn Recipes) -> Result<Self, RuleError> {
        let engine = Self::decode(b)?;
        engine.check(Some(recipes))?;
        Ok(engine)
    }

    fn check(&self, recipes: Option<&dyn Recipes>) -> Result<(), RuleError> {
        let s = &self.0;
        let groups = validate::groups(s.records.iter().map(|record| &record.rule))?;
        if !s.records.is_sorted_by_key(|rec| rec.rule.id)
            || s.records.iter().any(|r| !r.valid(s.last_step))
        {
            return Err(RuleError::InvalidState);
        }
        if let Some(recipes) = recipes {
            for group in groups.values() {
                validate::check_edges(group, recipes)?;
            }
        }
        Ok(())
    }
}
