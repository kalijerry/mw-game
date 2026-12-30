//! 指南页元数据、引用完整性校验、帮助入口解析与浏览返回栈。
pub use crate::page::parse_page;
use crate::{Goal, Quest};
use serde::{Deserialize, Serialize};

/// 指南页头部解析出的元数据。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageMeta {
    /// 页面唯一标识。
    pub id: String,
    /// 页面标题。
    pub title: String,
    /// 该页覆盖的物品标识列表。
    pub items: Vec<String>,
    /// 该页涉及的机制标识列表。
    pub mechanisms: Vec<String>,
}

/// 指南正文中嵌入的引用组件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Component {
    /// 物品引用。
    Item(String),
    /// 配方引用。
    Recipe(String),
    /// 结构引用。
    Structure(String),
    /// 订单示例引用。
    OrderExample(String),
}

/// 校验指南页引用时使用的登记集合查询回调。
pub struct Universe<'a> {
    /// 判断物品标识是否已注册。
    pub items: &'a dyn Fn(&str) -> bool,
    /// 判断配方标识是否已注册。
    pub recipes: &'a dyn Fn(&str) -> bool,
    /// 判断结构标识是否已注册。
    pub structures: &'a dyn Fn(&str) -> bool,
    /// 判断订单示例标识是否已注册。
    pub orders: &'a dyn Fn(&str) -> bool,
}

/// 指南页中发现的无效引用记录。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuideError {
    /// 出错指南页的路径。
    pub path: String,
    /// 缺失的目标标识。
    pub missing: String,
    /// 缺失引用的类别（`item`、`recipe`、`structure` 或 `order`）。
    pub kind: &'static str,
}

/// 校验各指南页头部物品与正文组件引用是否均在 `u` 中已注册。
pub fn check_pages(pages: &[(String, PageMeta, Vec<Component>)], u: &Universe) -> Vec<GuideError> {
    let mut errors = Vec::new();
    for (path, meta, components) in pages {
        let mut check = |key: &str, kind, known: &dyn Fn(&str) -> bool| {
            if !known(key) {
                errors.push(GuideError {
                    path: path.clone(),
                    missing: key.into(),
                    kind,
                });
            }
        };
        for key in &meta.items {
            check(key, "item", u.items);
        }
        for c in components {
            match c {
                Component::Item(k) => check(k, "item", u.items),
                Component::Recipe(k) => check(k, "recipe", u.recipes),
                Component::Structure(k) => check(k, "structure", u.structures),
                Component::OrderExample(k) => check(k, "order", u.orders),
            }
        }
    }
    errors
}

fn covers(page: &PageMeta, item: &str) -> bool {
    page.items.iter().any(|k| k == item)
}
/// 返回 `devices` 中未被任何指南页 `items` 覆盖的标识列表。
pub fn uncovered(devices: &[&str], pages: &[(String, PageMeta, Vec<Component>)]) -> Vec<String> {
    devices
        .iter()
        .filter(|item| !pages.iter().any(|(_, m, _)| covers(m, item)))
        .map(|&id| id.into())
        .collect()
}

/// 为物品查找到的首选帮助入口。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Help {
    /// 指向对应指南页标识。
    Guide(String),
    /// 指向对应配方标识。
    Recipe(String),
    /// 指向对应任务标识。
    Quest(String),
    /// 无可用帮助入口。
    None,
}

/// 按“指南页、配方、任务目标”的顺序为物品查找帮助入口。
pub fn help_for(
    item: &str,
    pages: &[PageMeta],
    recipes: &dyn Fn(&str) -> bool,
    quests: &[Quest],
) -> Help {
    if let Some(p) = pages.iter().find(|p| covers(p, item)) {
        return Help::Guide(p.id.clone());
    }
    if recipes(item) {
        return Help::Recipe(item.into());
    }
    for q in quests {
        match &q.goal {
            Goal::Obtain(k) | Goal::Place(k) | Goal::Deliver { item: k, .. } | Goal::Form(k)
                if k == item =>
            {
                return Help::Quest(q.id.clone())
            }
            _ => {}
        }
    }
    Help::None
}

/// 帮助界面的浏览历史栈。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Nav {
    stack: Vec<Help>,
}
impl Nav {
    /// 打开一条帮助入口；忽略 `Help::None`。
    pub fn open(&mut self, h: Help) {
        if h != Help::None {
            self.stack.push(h);
        }
    }
    /// 返回上一级帮助入口；栈空或仅剩一层时返回 `None`。
    pub fn back(&mut self) -> Option<Help> {
        self.stack.pop();
        self.stack.last().cloned()
    }
}
