//! 章节、任务、完成条件与奖励的数据形状，也就是章节文件里写的内容。

use mw_coord::Coord;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 给玩家看的文字：一句话，或按语言分开写（`{"zh": …, "en": …}`）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Text {
    /// 所有语言都显示同一句。
    One(String),
    /// 语言代码到文字。
    Many(BTreeMap<String, String>),
}

impl Default for Text {
    fn default() -> Self {
        Text::One(String::new())
    }
}

impl Text {
    /// 取某种语言的文字；没写这种语言时退回中文，再退回第一条。
    pub fn get(&self, lang: &str) -> &str {
        match self {
            Text::One(s) => s,
            Text::Many(map) => map
                .get(lang)
                .or_else(|| map.get("zh"))
                .or_else(|| map.values().next())
                .map_or("", String::as_str),
        }
    }
}

/// 一个键名，或几个可以互相顶替的键名。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Keys {
    /// 只认这一个。
    One(String),
    /// 任意一个都算。
    Any(Vec<String>),
}

impl Keys {
    /// 全部可接受的键名。
    pub fn all(&self) -> &[String] {
        match self {
            Keys::One(k) => std::slice::from_ref(k),
            Keys::Any(list) => list,
        }
    }

    /// 是否接受这个键名。
    pub fn accepts(&self, key: &str) -> bool {
        self.all().iter().any(|k| k == key)
    }
}

fn one() -> u32 {
    1
}

/// 一条完成条件。一个任务的全部条件都达到数量才算完成。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Task {
    /// 背包里同时持有这么多（不收走）。
    Have {
        /// 物品。
        item: Keys,
        /// 数量。
        #[serde(default = "one")]
        count: u32,
    },
    /// 交出这么多（收走），可以分多次、多人凑齐。
    Submit {
        /// 物品。
        item: Keys,
        /// 数量。
        #[serde(default = "one")]
        count: u32,
    },
    /// 解锁后亲手合成这么多。
    Craft {
        /// 物品。
        item: Keys,
        /// 数量。
        #[serde(default = "one")]
        count: u32,
    },
    /// 解锁后放置这么多。
    Place {
        /// 方块。
        block: Keys,
        /// 数量。
        #[serde(default = "one")]
        count: u32,
    },
    /// 解锁后挖掘这么多。
    Break {
        /// 方块。
        block: Keys,
        /// 数量。
        #[serde(default = "one")]
        count: u32,
    },
    /// 解锁后击败这么多。
    Kill {
        /// 生物种类。
        mob: Keys,
        /// 数量。
        #[serde(default = "one")]
        count: u32,
    },
    /// 到过某个维度；给了 `at` 时还要走到那个水平位置附近。
    Visit {
        /// 维度键名。
        dimension: String,
        /// 水平坐标 `[x, z]`。
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<[Coord; 2]>,
        /// 离 `at` 多近算到（格）。
        #[serde(default = "one")]
        radius: u32,
    },
    /// 玩法包上报的计数，例如产量、结构成形、研究完成；键名由上报方约定。
    Signal {
        /// 计数键名。
        key: String,
        /// 数量。
        #[serde(default = "one")]
        count: u32,
    },
    /// 玩家自己勾选。
    Check {},
}

impl Task {
    /// 要达到的数量。
    pub fn target(&self) -> u32 {
        match self {
            Task::Have { count, .. }
            | Task::Submit { count, .. }
            | Task::Craft { count, .. }
            | Task::Place { count, .. }
            | Task::Break { count, .. }
            | Task::Kill { count, .. }
            | Task::Signal { count, .. } => *count,
            Task::Visit { .. } | Task::Check {} => 1,
        }
    }

    /// 存进度用的标识：类型加对象。改任务里条件的顺序或数量不丢进度。
    pub fn key(&self) -> String {
        let join = |k: &Keys| k.all().join("|");
        match self {
            Task::Have { item, .. } => format!("have {}", join(item)),
            Task::Submit { item, .. } => format!("submit {}", join(item)),
            Task::Craft { item, .. } => format!("craft {}", join(item)),
            Task::Place { block, .. } => format!("place {}", join(block)),
            Task::Break { block, .. } => format!("break {}", join(block)),
            Task::Kill { mob, .. } => format!("kill {}", join(mob)),
            Task::Visit { dimension, at, .. } => match at {
                Some([x, z]) => format!("visit {dimension} {x} {z}"),
                None => format!("visit {dimension}"),
            },
            Task::Signal { key, .. } => format!("signal {key}"),
            Task::Check {} => "check".into(),
        }
    }
}

/// 若干个同一种物品。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stack {
    /// 物品。
    pub item: String,
    /// 数量。
    #[serde(default = "one")]
    pub count: u32,
}

/// 一份奖励。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Reward {
    /// 物品。
    Item {
        /// 物品。
        item: String,
        /// 数量。
        #[serde(default = "one")]
        count: u32,
    },
    /// 经验。
    Xp {
        /// 数量。
        amount: u32,
    },
    /// 工分；没启用经济玩法包时宿主忽略。
    Coins {
        /// 数量。
        amount: u32,
    },
    /// 几组里选一组。
    Choice {
        /// 可选的各组物品。
        options: Vec<Stack>,
    },
}

/// 一个章节。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chapter {
    /// 标识，写作 `包名:名称`。
    pub id: String,
    /// 标题。
    pub title: Text,
    /// 章节栏里的分组标题。
    #[serde(default)]
    pub group: Text,
    /// 图标物品。
    #[serde(default)]
    pub icon: String,
    /// 排序值，小的在前。
    #[serde(default)]
    pub order: i32,
    /// 节点按任务里写的 `pos` 摆；不写时窗口按前置关系自动排版。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub manual_layout: bool,
}

/// 一个任务节点。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Quest {
    /// 标识，写作 `包名:名称`。进度按它记。
    pub id: String,
    /// 所属章节标识。
    pub chapter: String,
    /// 标题。
    pub title: Text,
    /// 说明。
    #[serde(default)]
    pub desc: Text,
    /// 图标物品；空着时由界面从条件里挑。
    #[serde(default)]
    pub icon: String,
    /// 节点图上的位置（界面格，不是世界坐标）。
    #[serde(default)]
    pub pos: [i16; 2],
    /// 前置任务，可以跨章节。
    #[serde(default)]
    pub requires: Vec<String>,
    /// 前置里至少完成几个；不写表示全部。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub need: Option<u32>,
    /// 可选任务不计入章节进度。
    #[serde(default)]
    pub optional: bool,
    /// 解锁前不显示。
    #[serde(default)]
    pub hidden: bool,
    /// 可重复：完成后过这么多游戏毫秒重新开始。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat_ms: Option<u64>,
    /// 完成条件。
    pub tasks: Vec<Task>,
    /// 奖励。
    #[serde(default)]
    pub rewards: Vec<Reward>,
}
