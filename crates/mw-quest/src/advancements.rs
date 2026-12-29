//! 数据驱动的进度里程碑树定义：六大标签分支树、三级框型、触发器与树校验。
//!
//! 进度树与既有任务书（[`crate::Book`]）并存互补，只消费游戏事件与游戏毫秒，
//! 不读取墙钟、不使用线程或 `unsafe`。

use crate::advancements_progress::AdvProgress;
use crate::Text;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// 节点键名长度上限。
pub const MAX_ADV_KEY_LEN: usize = 128;

/// 里程碑树顶层标签页（纯底座六大分支）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdvTab {
    /// 生存主分支。
    Survival,
    /// 炽隙维度分支。
    CinderRift,
    /// 终境虚空圣所分支。
    VoidSanctum,
    /// 冒险探索分支。
    Adventure,
    /// 农牧生态分支。
    Farming,
    /// 信号生电分支。
    Signal,
}

impl AdvTab {
    /// 按界面展示顺序返回全部六个标签。
    pub const fn all() -> [Self; 6] {
        [
            Self::Survival,
            Self::CinderRift,
            Self::VoidSanctum,
            Self::Adventure,
            Self::Farming,
            Self::Signal,
        ]
    }

    /// 稳定字符串键名。
    pub const fn key(self) -> &'static str {
        match self {
            Self::Survival => "survival",
            Self::CinderRift => "cinder_rift",
            Self::VoidSanctum => "void_sanctum",
            Self::Adventure => "adventure",
            Self::Farming => "farming",
            Self::Signal => "signal",
        }
    }

    /// 语言包翻译键。
    pub const fn title_key(self) -> &'static str {
        match self {
            Self::Survival => "ui.adv.tab.survival",
            Self::CinderRift => "ui.adv.tab.cinder_rift",
            Self::VoidSanctum => "ui.adv.tab.void_sanctum",
            Self::Adventure => "ui.adv.tab.adventure",
            Self::Farming => "ui.adv.tab.farming",
            Self::Signal => "ui.adv.tab.signal",
        }
    }
}

/// 里程碑节点的框型级别，决定弹窗样式、节点框型与默认全服播报策略。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdvFrame {
    /// 普通任务（圆角矩形框）。
    #[default]
    Task,
    /// 阶段目标（切角菱边双线框）。
    Goal,
    /// 高难挑战（雕花金边徽章框，默认全服播报）。
    Challenge,
}

impl AdvFrame {
    /// 是否默认触发联机全服聊天播报。
    pub const fn announces_by_default(self) -> bool {
        matches!(self, Self::Goal | Self::Challenge)
    }

    /// 弹窗与徽章的翻译键。
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Task => "ui.adv.frame.task",
            Self::Goal => "ui.adv.frame.goal",
            Self::Challenge => "ui.adv.frame.challenge",
        }
    }
}

/// 里程碑解锁条件。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AdvTrigger {
    /// 挖掘指定方块（接受任意一个匹配键）。
    BreakBlock {
        /// 方块键列表（省略 `base:` 前缀或带前缀均可匹配）。
        keys: Vec<String>,
    },
    /// 放置指定方块。
    PlaceBlock {
        /// 方块键列表。
        keys: Vec<String>,
    },
    /// 合成指定物品。
    CraftItem {
        /// 物品键列表。
        keys: Vec<String>,
    },
    /// 使用指定物品或交互方块。
    UseItem {
        /// 物品键列表。
        keys: Vec<String>,
    },
    /// 击杀指定生物（空列表表示任意生物）。
    KillMob {
        /// 生物键列表。
        #[serde(default)]
        keys: Vec<String>,
    },
    /// 抵达指定维度。
    VisitDimension {
        /// 完整维度键名（如 `base:cinder_rift`）。
        dimension: String,
    },
    /// 在普通床上入睡过夜。
    SleepBed,
    /// 在草席床上入睡过夜。
    SleepStrawBed,
    /// 完成村民交易。
    Trade,
    /// 累计跳跃。
    Jump,
    /// 累计某类移动距离（毫米，取统计账本中的单调总量）。
    MoveDistance {
        /// 移动类别键：`walk`、`sprint`、`swim`、`glide`、`ride`。
        kind: String,
    },
    /// 通用信号计数。
    Signal {
        /// 稳定信号键。
        key: String,
    },
}

/// 单个里程碑节点定义。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdvNode {
    /// 稳定标识（写作 `包名:名称`）。
    pub id: String,
    /// 所属顶层标签。
    pub tab: AdvTab,
    /// 框型级别。
    #[serde(default)]
    pub frame: AdvFrame,
    /// 父节点标识（同标签内连线；`None` 为根）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// 画布网格坐标（界面格，非世界坐标）。
    #[serde(default)]
    pub pos: [i16; 2],
    /// 图标键名（可为空）。
    #[serde(default)]
    pub icon: String,
    /// 标题。
    pub title: Text,
    /// 说明。
    #[serde(default)]
    pub desc: Text,
    /// 触发条件。
    pub trigger: AdvTrigger,
    /// 需达到的整数目标值（至少为 1）。
    #[serde(default = "default_target")]
    pub target: u64,
    /// 可选历练值奖励（事务提交成功后才发放）。
    #[serde(default)]
    pub xp_reward: u64,
    /// 是否显式开启联机全服播报。
    #[serde(default)]
    pub announce: bool,
    /// 未解锁前是否隐藏。
    #[serde(default)]
    pub hidden: bool,
}

fn default_target() -> u64 {
    1
}

impl AdvNode {
    /// 解锁后是否应向联机全服聊天播报。
    pub fn should_announce(&self) -> bool {
        self.announce || self.frame.announces_by_default()
    }
}

/// 校验完成后的进度里程碑树。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AdvTree {
    pub(crate) nodes: Vec<AdvNode>,
    index: BTreeMap<String, usize>,
}

impl AdvTree {
    /// 从 JSON 文本构建里程碑树；自动剔除非法标识、重复项与悬空父引用。
    pub fn from_json(text: &str) -> Result<Self, String> {
        let raw: Vec<AdvNode> =
            serde_json::from_str(text).map_err(|e| format!("解析里程碑树失败：{e}"))?;
        Ok(Self::build(raw))
    }

    /// 校验并构建里程碑树。
    pub fn build(raw: Vec<AdvNode>) -> Self {
        let mut nodes = Vec::new();
        let mut index = BTreeMap::new();
        for mut node in raw {
            if !valid_id(&node.id) || index.contains_key(&node.id) {
                continue;
            }
            node.target = node.target.max(1);
            index.insert(node.id.clone(), nodes.len());
            nodes.push(node);
        }
        let known: BTreeSet<String> = index.keys().cloned().collect();
        for node in &mut nodes {
            if node
                .parent
                .as_deref()
                .is_some_and(|p| p == node.id || !known.contains(p))
            {
                node.parent = None;
            }
        }
        Self { nodes, index }
    }

    /// 全部节点。
    pub fn nodes(&self) -> &[AdvNode] {
        &self.nodes
    }

    /// 按标识查节点。
    pub fn get(&self, id: &str) -> Option<&AdvNode> {
        self.index.get(id).and_then(|&i| self.nodes.get(i))
    }

    /// 返回指定标签下的节点引用。
    pub fn nodes_in_tab(&self, tab: AdvTab) -> Vec<&AdvNode> {
        self.nodes.iter().filter(|n| n.tab == tab).collect()
    }

    /// 统计某个标签下 `(已完成数, 总数)`。
    pub fn tab_progress(&self, tab: AdvTab, prog: &AdvProgress) -> (usize, usize) {
        let mut done = 0;
        let mut total = 0;
        for n in self.nodes.iter().filter(|n| n.tab == tab) {
            total += 1;
            if prog.is_unlocked(&n.id) {
                done += 1;
            }
        }
        (done, total)
    }
}

pub(crate) fn bare_key(k: &str) -> &str {
    k.strip_prefix("base:").unwrap_or(k)
}

pub(crate) fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ADV_KEY_LEN
        && id.contains(':')
        && !id.chars().any(|c| c.is_control() || c.is_whitespace())
}
