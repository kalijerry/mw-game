//! 场景分类表：每个场景必须写在某一类的文件里。
//!
//! 加场景时在对应类别的文件里加一项，它自动进大地图并在传送大厅得到一个台。占地几百格的场景
//! 还要在 `map/layout.rs` 的大场景表里登记。菜单里的类别在 [`GROUPS`]，加一行要补
//! `ui.trial.group.<标识>.name|desc` 两个语言包键。

mod action;
mod factory;
mod farm;
mod grand;
mod logistics;
mod magic;
mod mega;
mod travel;
mod visuals;

use crate::Trial;

/// 一类场景，对应试玩页里的一个入口。
pub struct Group {
    /// 稳定标识。
    pub id: &'static str,
    /// 这一类的场景，按菜单里的顺序。
    pub trials: &'static [Trial],
}

/// 标题菜单里的类别，按菜单里的顺序。
pub const GROUPS: &[Group] = &[
    Group {
        id: "map",
        trials: grand::TRIALS,
    },
    Group {
        id: "visuals",
        trials: visuals::TRIALS,
    },
];

/// 合在大地图里的类别，菜单里不单列；单个场景仍能按标识搭。
pub(crate) const ZONES: &[Group] = &[
    Group {
        id: "factory",
        trials: factory::TRIALS,
    },
    Group {
        id: "farm",
        trials: farm::TRIALS,
    },
    Group {
        id: "logistics",
        trials: logistics::TRIALS,
    },
    Group {
        id: "magic",
        trials: magic::TRIALS,
    },
    Group {
        id: "travel",
        trials: travel::TRIALS,
    },
    Group {
        id: "mega",
        trials: mega::TRIALS,
    },
    Group {
        id: "action",
        trials: action::TRIALS,
    },
];

/// 全部类别：大地图的各区，再加菜单里的。
pub fn categories() -> impl Iterator<Item = &'static Group> {
    ZONES.iter().chain(GROUPS)
}

/// 全部场景。
pub fn all() -> impl Iterator<Item = &'static Trial> {
    categories().flat_map(|g| g.trials)
}
