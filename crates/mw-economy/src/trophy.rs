//! 里程碑奖杯、阶段限制挑战与按事件去重的通知队列。
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// 阶段挑战的约束条件。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Challenge {
    /// 阶段内累计能耗不得超过上限（恰好达到上限仍保留资格）。
    LowEnergy {
        /// 允许的累计能耗上限。
        limit: u64,
    },
    /// 阶段内不得使用指定工具。
    NoTool {
        /// 禁止使用的工具标识。
        tool: String,
    },
}

/// 已颁发的奖杯或里程碑记录。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Award {
    /// 奖杯或挑战标识。
    pub id: String,
    /// 颁发时的游戏日。
    pub day: u32,
    /// 获颁玩家标识。
    pub player: u64,
    /// 里程碑触发事件编号；挑战奖杯为 `None`。
    pub event_id: Option<u64>,
}

/// 挑战进度推进时产生的事件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChallengeEvent {
    /// 某挑战在指定阶段失去资格。
    Failed {
        /// 失败的挑战标识。
        id: String,
        /// 发生失败的阶段编号。
        phase: u8,
    },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Attempt {
    phase: u8,
    used: u64,
}

/// 里程碑奖杯与阶段挑战账本。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trophies {
    challenges: BTreeMap<String, Challenge>,
    awarded: BTreeMap<String, Award>,
    enrolled: BTreeMap<String, Attempt>,
    failed: BTreeMap<String, u8>,
    finished: Option<u8>,
}

impl Trophies {
    /// 使用给定挑战定义创建空账本。
    pub fn new(challenges: impl IntoIterator<Item = (String, Challenge)>) -> Self {
        Self {
            challenges: challenges.into_iter().collect(),
            ..Self::default()
        }
    }
    /// 查询指定标识对应的已颁发记录。
    pub fn award(&self, id: &str) -> Option<&Award> {
        self.awarded.get(id)
    }
    /// 颁发非挑战类里程碑奖杯；若与挑战同名或已颁发则返回 `None`。
    pub fn milestone(&mut self, id: &str, event_id: u64, day: u32, player: u64) -> Option<Award> {
        if self.challenges.contains_key(id) || self.awarded.contains_key(id) {
            return None;
        }
        let award = Award {
            id: id.into(),
            day,
            player,
            event_id: Some(event_id),
        };
        self.awarded.insert(id.into(), award.clone());
        Some(award)
    }
    /// 报名参加指定阶段的挑战；不满足前置条件时返回 `false`。
    pub fn enroll(&mut self, id: &str, phase: u8) -> bool {
        if !self.challenges.contains_key(id)
            || self.awarded.contains_key(id)
            || self.enrolled.contains_key(id)
            || self.failed.get(id).is_some_and(|p| *p >= phase)
            || self.finished.is_some_and(|p| p >= phase)
        {
            return false;
        }
        self.enrolled.insert(id.into(), Attempt { phase, used: 0 });
        true
    }

    /// used 是本次新增消耗。恰好达到上限仍有资格。
    pub fn on_energy(&mut self, phase: u8, used: u64) -> Vec<ChallengeEvent> {
        self.observe(phase, |c, a| {
            let Challenge::LowEnergy { limit } = c else {
                return false;
            };
            if a.used.checked_add(used).is_none_or(|sum| sum > *limit) {
                return true;
            }
            a.used += used;
            false
        })
    }
    /// 观察阶段内使用指定工具的行为，返回本次因此失败的挑战事件。
    pub fn on_tool(&mut self, phase: u8, key: &str) -> Vec<ChallengeEvent> {
        self.observe(
            phase,
            |c, _| matches!(c,Challenge::NoTool{tool} if tool==key),
        )
    }
    fn observe(
        &mut self,
        phase: u8,
        fail: impl Fn(&Challenge, &mut Attempt) -> bool,
    ) -> Vec<ChallengeEvent> {
        let mut events = Vec::new();
        self.enrolled.retain(|id, a| {
            if a.phase == phase && self.challenges.get(id).is_some_and(|c| fail(c, a)) {
                events.push(ChallengeEvent::Failed {
                    id: id.clone(),
                    phase,
                });
                self.failed.insert(id.clone(), phase);
                false
            } else {
                true
            }
        });
        events
    }
    /// 结束指定阶段并为仍保持资格的报名挑战颁发奖杯；已结算或更早阶段不重复处理。
    pub fn finish_phase(&mut self, phase: u8, day: u32, player: u64) -> Vec<Award> {
        if self.finished.is_some_and(|p| p >= phase) {
            return vec![];
        }
        self.finished = Some(phase);
        let mut awards = Vec::new();
        self.enrolled.retain(|id, a| {
            if a.phase == phase {
                let award = Award {
                    id: id.clone(),
                    day,
                    player,
                    event_id: None,
                };
                self.awarded.insert(id.clone(), award.clone());
                awards.push(award);
            }
            a.phase > phase
        });
        awards
    }
    pub(crate) fn valid(&self) -> bool {
        self.enrolled.iter().all(|(id, a)| {
            !self.awarded.contains_key(id)
                && self.failed.get(id).is_none_or(|p| *p < a.phase)
                && self.finished.is_none_or(|p| p < a.phase)
                && match self.challenges.get(id) {
                    Some(Challenge::LowEnergy { limit }) => a.used <= *limit,
                    Some(Challenge::NoTool { .. }) => a.used == 0,
                    None => false,
                }
        }) && self
            .awarded
            .iter()
            .all(|(id, a)| *id == a.id && self.challenges.contains_key(id) == a.event_id.is_none())
    }
}

/// 按事件编号去重的待展示通知队列。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoticeQueue {
    seen: BTreeSet<u64>,
    queue: VecDeque<(u64, String)>,
}
impl NoticeQueue {
    /// 若事件编号未见过则将通知入队并返回 `true`，否则忽略并返回 `false`。
    pub fn push(&mut self, event_id: u64, text: &str) -> bool {
        if !self.seen.insert(event_id) {
            return false;
        }
        self.queue.push_back((event_id, text.into()));
        true
    }
    /// 弹出队首通知 `(事件编号, 文本)`；队列为空时返回 `None`。
    pub fn pop(&mut self) -> Option<(u64, String)> {
        self.queue.pop_front()
    }
}
