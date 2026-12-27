//! 条件的种类，以及哪些写法只有调度控制器能用。

use crate::{Program, Stmt, Test};
use mw_filter::Rule;

/// 条件语句判断的内容。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Check {
    /// 这些名字里某类物品的件数。
    Stock {
        /// 数哪些名字里的库存。
        labels: Vec<String>,
        /// 数哪些物品（件数相加）。
        filter: Rule,
        /// 比较方式。
        test: Test,
        /// 比较的件数。
        n: u32,
    },
    /// 这些名字里有任一台机器停着。
    Stalled {
        /// 机器名字。
        labels: Vec<String>,
        /// 为什么停。
        why: Stall,
    },
    /// 控制器收到的信号强度。
    Signal {
        /// 比较方式。
        test: Test,
        /// 比较的强度，0 到 15。
        level: u8,
    },
}

/// 停工原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stall {
    /// 任何原因。
    Any,
    /// 缺料。
    Missing,
    /// 缺电。
    NoPower,
    /// 产物没处放。
    Blocked,
}

impl Stall {
    /// 三种写法里的词：句式关键字与 Luau 字符串。
    pub(crate) const WORDS: [(Stall, &'static str, &'static str); 4] = [
        (Stall::Any, "停工", "any"),
        (Stall::Missing, "缺料", "missing"),
        (Stall::NoPower, "缺电", "power"),
        (Stall::Blocked, "堵料", "blocked"),
    ];

    pub(crate) fn words(self) -> (&'static str, &'static str) {
        let found = Self::WORDS.iter().find(|w| w.0 == self);
        found.map_or(("停工", "any"), |w| (w.1, w.2))
    }
}

impl Check {
    /// 条件里提到的名字。
    pub fn labels(&self) -> &[String] {
        match self {
            Check::Stock { labels, .. } | Check::Stalled { labels, .. } => labels,
            Check::Signal { .. } => &[],
        }
    }
}

fn advanced(body: &[Stmt]) -> bool {
    body.iter().any(|stmt| match stmt {
        Stmt::Move(_) => false,
        Stmt::If(i) => {
            !matches!(i.check, Check::Stock { .. }) || advanced(&i.then) || advanced(&i.other)
        }
        Stmt::Switch { .. } | Stmt::Restock { .. } | Stmt::Feed(_) | Stmt::Emit(_) => true,
    })
}

impl Program {
    /// 用到了只有调度控制器才能执行的写法。
    pub fn needs_dispatch(&self) -> bool {
        self.triggers.iter().any(|t| advanced(&t.body))
    }
}
