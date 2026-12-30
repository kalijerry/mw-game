//! 任务工分奖励、兑换目录加载与每日限购结算账本。
use crate::DataError;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// 普通任务奖励的工分。
pub const REWARD_NORMAL: u32 = 1;
/// 星标关键任务奖励的工分。
pub const REWARD_STAR: u32 = 5;

/// 按是否带星标返回对应的任务工分奖励。
pub fn coin_reward(star: bool) -> u32 {
    if star {
        REWARD_STAR
    } else {
        REWARD_NORMAL
    }
}

/// 兑换条目的类别及解锁阶段规则。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum EntryKind {
    /// 便利条目：达到 `unlock_stage` 可兑换，前一阶段提前展示。
    Convenience {
        /// 解锁所需的玩家阶段。
        unlock_stage: u8,
    },
    /// 材料条目：仅在 `stage + 1` 阶段可兑换，在 `stage` 当阶段（且未达 `u8::MAX`）提前展示。
    Material {
        /// 材料所属阶段。
        stage: u8,
    },
}

/// 单条可兑换项的定义。
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExchangeEntry {
    /// 条目唯一标识。
    pub id: String,
    /// 条目类别与阶段条件。
    pub kind: EntryKind,
    /// 单次兑换所需工分。
    pub price: u32,
    /// 每日最大兑换次数。
    pub daily_limit: u32,
    /// 单次兑换发放的 `(物品标识, 数量)`。
    pub give: (String, u32),
}

/// 玩家的工分账户与当日限购记录。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Account {
    /// 当前可用工分余额。
    pub coins: u64,
    day: u32,
    bought: BTreeMap<String, u32>,
}

impl Account {
    /// 以指定初始工分创建账户。
    pub fn new(coins: u64) -> Self {
        Self {
            coins,
            ..Self::default()
        }
    }
    /// 查询条目在指定游戏日已兑换的次数；非账户记录日返回 0。
    pub fn bought(&self, id: &str, day: u32) -> u32 {
        if day == self.day {
            self.bought.get(id).copied().unwrap_or(0)
        } else {
            0
        }
    }
}

/// 兑换条目在当前玩家阶段下的可见状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visibility {
    /// 当前阶段可直接兑换。
    Buyable,
    /// 下一阶段解锁，当前仅作预览展示。
    NextStage,
}

/// 兑换结算失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuyError {
    /// 目录中不存在该条目。
    Unknown,
    /// 当前阶段不可兑换或传入的游戏日早于账户记录日。
    NotUnlocked,
    /// 账户余额不足以支付本次兑换。
    NotEnough {
        /// 本次兑换所需工分。
        need: u64,
        /// 账户当前工分余额。
        have: u64,
    },
    /// 超过每日限购或发放总数发生整数溢出。
    LimitReached {
        /// 该条目的每日兑换上限。
        limit: u32,
    },
}

/// 已加载并校验通过的兑换目录。
#[derive(Clone, Debug)]
pub struct Exchange {
    /// 可参与展示与结算的兑换条目列表。
    pub entries: Vec<ExchangeEntry>,
}

impl EntryKind {
    fn visibility(self, player_stage: u8) -> Option<Visibility> {
        let next = player_stage.checked_add(1);
        match self {
            Self::Material { stage } if stage.checked_add(1) == Some(player_stage) => {
                Some(Visibility::Buyable)
            }
            Self::Material { stage } if stage == player_stage && next.is_some() => {
                Some(Visibility::NextStage)
            }
            Self::Convenience { unlock_stage } if unlock_stage <= player_stage => {
                Some(Visibility::Buyable)
            }
            Self::Convenience { unlock_stage } if next == Some(unlock_stage) => {
                Some(Visibility::NextStage)
            }
            _ => None,
        }
    }
}

impl Exchange {
    /// 返回当前玩家阶段下所有可见的条目及其可见性。
    pub fn listing(&self, player_stage: u8) -> Vec<(&ExchangeEntry, Visibility)> {
        self.entries
            .iter()
            .filter_map(|entry| Some((entry, entry.kind.visibility(player_stage)?)))
            .collect()
    }

    /// 传入单调的游戏日。余额、限购和交付数量都通过检查后才结算。
    pub fn buy(
        &self,
        acc: &mut Account,
        id: &str,
        times: u32,
        player_stage: u8,
        day: u32,
    ) -> Result<(String, u32), BuyError> {
        let entry = self
            .entries
            .iter()
            .find(|e| e.id == id)
            .ok_or(BuyError::Unknown)?;
        if entry.kind.visibility(player_stage) != Some(Visibility::Buyable) || day < acc.day {
            return Err(BuyError::NotUnlocked);
        }
        let limit = entry.daily_limit;
        let bought = acc.bought(id, day);
        if times > limit.saturating_sub(bought) {
            return Err(BuyError::LimitReached { limit });
        }
        let count = entry
            .give
            .1
            .checked_mul(times)
            .ok_or(BuyError::LimitReached { limit })?;
        let need = u64::from(times) * u64::from(entry.price);
        if need > acc.coins {
            return Err(BuyError::NotEnough {
                need,
                have: acc.coins,
            });
        }
        if times != 0 {
            if day > acc.day {
                acc.bought.clear();
                acc.day = day;
            }
            acc.coins -= need;
            acc.bought.insert(id.into(), bought + times);
        }
        Ok((entry.give.0.clone(), count))
    }

    /// 明确标为 pending 的样例保留在内容文件里，定价前不进入可见列表。
    pub fn from_json(text: &str) -> Result<Exchange, DataError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Data {
            entries: Vec<Row>,
        }
        #[derive(Deserialize)]
        #[serde(untagged, deny_unknown_fields)]
        enum Row {
            Ready(ExchangeEntry),
            Pending {
                id: String,
                #[serde(rename = "kind")]
                _kind: EntryKind,
                pending: String,
            },
        }
        let mut entries = Vec::new();
        let mut ids = BTreeSet::new();
        for row in serde_json::from_str::<Data>(text)?.entries {
            let id = match &row {
                Row::Ready(entry) => &entry.id,
                Row::Pending { id, .. } => id,
            };
            if id.trim().is_empty() || !ids.insert(id.clone()) {
                return Err(DataError(format!("重复或空兑换条目 {id}")));
            }
            match row {
                Row::Ready(e) => {
                    if e.price == 0
                        || e.daily_limit == 0
                        || e.give.0.trim().is_empty()
                        || e.give.1 == 0
                        || e.give.1.checked_mul(e.daily_limit).is_none()
                    {
                        return Err(DataError(format!("无效兑换条目 {}", e.id)));
                    }
                    entries.push(e);
                }
                Row::Pending { ref pending, .. } if pending.trim().is_empty() => {
                    return Err(DataError(format!("缺少待确认内容 {id}")))
                }
                Row::Pending { .. } => {}
            }
        }
        Ok(Self { entries })
    }
}
