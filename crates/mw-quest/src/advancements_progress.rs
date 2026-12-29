//! 进度里程碑事件驱动与单玩家确定性整数账本（含防放大编解码）。

use crate::advancements::{bare_key, valid_id, AdvNode, AdvTree, AdvTrigger};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// 编码字节上限，防畸形输入放大内存。
pub const MAX_ADV_BYTES: usize = 256 * 1024;
/// 单名玩家最多记录的节点或计数条数上限。
pub const MAX_ADV_ENTRIES: usize = 4096;
const WIRE_MAGIC: &[u8; 4] = b"MWAV";
const WIRE_VERSION: u32 = 1;

/// 驱动里程碑判定的游戏事件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdvEvent<'a> {
    /// 挖掘方块。
    Broke(&'a str),
    /// 放置方块。
    Placed(&'a str),
    /// 合成物品（数量）。
    Crafted(&'a str, u64),
    /// 使用物品。
    Used(&'a str),
    /// 击杀生物。
    Killed(&'a str),
    /// 访问维度。
    VisitedDim(&'a str),
    /// 普通床睡眠成功。
    SleptBed,
    /// 草席床睡眠成功。
    SleptStrawBed,
    /// 完成交易。
    Traded(u64),
    /// 跳跃。
    Jumped(u64),
    /// 某类移动累计总毫米数（来自确定性统计账本）。
    DistanceTotal {
        /// 移动类别键。
        kind: &'a str,
        /// 当前累计总毫米数。
        total_mm: u64,
    },
    /// 通用事件信号。
    Signal(&'a str, u64),
}

fn any_key_matches(keys: &[String], candidate: &str) -> bool {
    let want = bare_key(candidate);
    keys.is_empty() || keys.iter().any(|k| bare_key(k) == want)
}

/// 触发器是否匹配事件，以及返回 `(是否覆盖总量, 增量或总量)`。
fn trigger_delta(trigger: &AdvTrigger, event: AdvEvent<'_>) -> Option<(bool, u64)> {
    match (trigger, event) {
        (AdvTrigger::BreakBlock { keys }, AdvEvent::Broke(k)) if any_key_matches(keys, k) => {
            Some((false, 1))
        }
        (AdvTrigger::PlaceBlock { keys }, AdvEvent::Placed(k)) if any_key_matches(keys, k) => {
            Some((false, 1))
        }
        (AdvTrigger::CraftItem { keys }, AdvEvent::Crafted(k, n))
            if n > 0 && any_key_matches(keys, k) =>
        {
            Some((false, n))
        }
        (AdvTrigger::UseItem { keys }, AdvEvent::Used(k)) if any_key_matches(keys, k) => {
            Some((false, 1))
        }
        (AdvTrigger::KillMob { keys }, AdvEvent::Killed(k)) if any_key_matches(keys, k) => {
            Some((false, 1))
        }
        (AdvTrigger::VisitDimension { dimension }, AdvEvent::VisitedDim(dim))
            if dimension == dim =>
        {
            Some((false, 1))
        }
        (AdvTrigger::SleepBed, AdvEvent::SleptBed) => Some((false, 1)),
        (AdvTrigger::SleepStrawBed, AdvEvent::SleptStrawBed) => Some((false, 1)),
        (AdvTrigger::Trade, AdvEvent::Traded(n)) if n > 0 => Some((false, n)),
        (AdvTrigger::Jump, AdvEvent::Jumped(n)) if n > 0 => Some((false, n)),
        (
            AdvTrigger::MoveDistance { kind },
            AdvEvent::DistanceTotal {
                kind: got,
                total_mm,
            },
        ) if kind == got => Some((true, total_mm)),
        (AdvTrigger::Signal { key }, AdvEvent::Signal(got, n)) if n > 0 && key == got => {
            Some((false, n))
        }
        _ => None,
    }
}

/// 单名玩家的里程碑进度整数账本（各玩家独立，防溢出与畸形字节放大）。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AdvProgress {
    /// 各节点累计计数（不超过目标值）。
    pub counts: BTreeMap<String, u64>,
    /// 已解锁节点及解锁时的游戏毫秒。
    pub unlocked: BTreeMap<String, u64>,
    /// 历练奖励已通过事务发放完成的节点集合。
    pub rewarded: BTreeSet<String>,
    /// 已向聊天栏播报过的节点集合（幂等防刷屏）。
    pub announced: BTreeSet<String>,
    /// 历练发奖事务的单调修订号（供崩溃重放幂等核对）。
    pub reward_rev: u64,
}

impl AdvProgress {
    /// 是否没有任何进度记录。
    pub fn is_empty(&self) -> bool {
        self.counts.is_empty()
            && self.unlocked.is_empty()
            && self.rewarded.is_empty()
            && self.announced.is_empty()
            && self.reward_rev == 0
    }

    /// 节点是否已解锁。
    pub fn is_unlocked(&self, id: &str) -> bool {
        self.unlocked.contains_key(id)
    }

    /// 当前节点计数。
    pub fn count(&self, id: &str) -> u64 {
        self.counts.get(id).copied().unwrap_or(0)
    }

    /// 节点的前置父节点是否已解锁（无父节点视为已满足）。
    pub fn parent_met(&self, node: &AdvNode) -> bool {
        node.parent.as_deref().is_none_or(|p| self.is_unlocked(p))
    }

    /// 记录一次游戏事件，返回本次新解锁的节点标识列表。
    pub fn record(&mut self, tree: &AdvTree, event: AdvEvent<'_>, now_ms: u64) -> Vec<String> {
        let mut newly = Vec::new();
        // 先算满足前置条件的候选节点，同一事件不会连锁解开刚解锁的子节点。
        let candidates: Vec<(String, u64, bool, u64)> = tree
            .nodes
            .iter()
            .filter(|n| !self.is_unlocked(&n.id) && self.parent_met(n))
            .filter_map(|n| {
                let (absolute, val) = trigger_delta(&n.trigger, event)?;
                Some((n.id.clone(), n.target, absolute, val))
            })
            .collect();
        for (id, target, absolute, val) in candidates {
            let cur = self.counts.get(&id).copied().unwrap_or(0);
            let next = if absolute {
                cur.max(val)
            } else {
                cur.saturating_add(val)
            }
            .min(target);
            if next != cur {
                self.counts.insert(id.clone(), next);
            }
            if next >= target {
                self.unlocked.insert(id.clone(), now_ms);
                newly.push(id);
            }
        }
        newly
    }

    /// 列出已解锁、配置了历练值奖励且尚未成功发放的节点 `(id, xp)`。
    pub fn pending_xp_rewards(&self, tree: &AdvTree) -> Vec<(String, u64)> {
        tree.nodes
            .iter()
            .filter(|n| {
                n.xp_reward > 0 && self.is_unlocked(&n.id) && !self.rewarded.contains(&n.id)
            })
            .map(|n| (n.id.clone(), n.xp_reward))
            .collect()
    }

    /// 在宿主确认发奖事务已落盘成功后登记已发奖。
    pub fn mark_rewarded(&mut self, id: &str) {
        self.rewarded.insert(id.to_owned());
    }

    /// 取出尚待全服播报的已解锁节点并标记为已播报（幂等）。
    pub fn take_announcements(&mut self, tree: &AdvTree) -> Vec<String> {
        let mut out = Vec::new();
        for node in &tree.nodes {
            if node.should_announce()
                && self.is_unlocked(&node.id)
                && self.announced.insert(node.id.clone())
            {
                out.push(node.id.clone());
            }
        }
        out
    }

    /// 编码为带魔数与版本号的紧凑字节；为空时返回空切片以兼容旧分片。
    /// 序列化失败或超过 [`MAX_ADV_BYTES`] 时返回错误，严禁静默覆盖为空字节。
    pub fn encode_bytes(&self) -> Result<Vec<u8>, String> {
        if self.is_empty() {
            return Ok(Vec::new());
        }
        let body = serde_json::to_vec(self).map_err(|e| format!("里程碑进度序列化失败：{e}"))?;
        if body.len() + 8 > MAX_ADV_BYTES {
            return Err("里程碑进度编码字节超过上限".into());
        }
        let mut out = Vec::with_capacity(body.len() + 8);
        out.extend_from_slice(WIRE_MAGIC);
        out.extend_from_slice(&WIRE_VERSION.to_le_bytes());
        out.extend_from_slice(&body);
        Ok(out)
    }

    /// 解码并严格校验字节长度、魔数、版本、键名与条目数上限。
    pub fn decode_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.is_empty() {
            return Ok(Self::default());
        }
        if bytes.len() > MAX_ADV_BYTES || bytes.len() < 8 {
            return Err("里程碑进度字节长度越界".into());
        }
        if &bytes[..4] != WIRE_MAGIC {
            return Err("里程碑进度魔数无效".into());
        }
        let ver = u32::from_le_bytes(bytes[4..8].try_into().map_err(|_| "版本头损坏")?);
        if ver != WIRE_VERSION {
            return Err("里程碑进度版本不受支持".into());
        }
        let parsed: Self =
            serde_json::from_slice(&bytes[8..]).map_err(|e| format!("里程碑进度解码失败：{e}"))?;
        parsed.validate()?;
        Ok(parsed)
    }

    fn validate(&self) -> Result<(), String> {
        if self.counts.len() > MAX_ADV_ENTRIES
            || self.unlocked.len() > MAX_ADV_ENTRIES
            || self.rewarded.len() > MAX_ADV_ENTRIES
            || self.announced.len() > MAX_ADV_ENTRIES
        {
            return Err("里程碑进度条目数超限".into());
        }
        let keys = self
            .counts
            .keys()
            .chain(self.unlocked.keys())
            .chain(self.rewarded.iter())
            .chain(self.announced.iter());
        for k in keys {
            if !valid_id(k) {
                return Err("里程碑进度包含非法键名".into());
            }
        }
        Ok(())
    }
}
