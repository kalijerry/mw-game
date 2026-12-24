//! 路标域的宿主无关状态：命令执行、查询与存档入口。单机与服务端共用这一份。
//!
//! 命令是空白分隔的文本，可在最前面加 `@维度`（不含空白，至多 [`DIM_MAX`] 个字）指明作用的维度，
//! 缺省为 [`DEFAULT_DIM`]。同名覆盖、名称重复、死亡点保留个数都按维度分开算。
//! - `add x y z 名称…`：新增，同维度同名（不分大小写）则覆盖，返回新编号的小端四字节。
//! - `remove 编号`、`remove_name 名称…`：删除。
//! - `beam|team|enable|global 编号 0|1`：光柱、队伍可见、启用、全局（0 为局部，受渲染距离限制）。`color 编号 0..7`、`icon 编号 n`、`group 编号 分组名|-`。
//! - `select 编号`：选作指南针目标（0 取消）。
//! - `color_name 颜色 名称…`、`enable_name 0|1 名称…`、`global_name 0|1 名称…`、`group_name 分组名|- 名称…`、`rename_name 旧名词数 旧名… 新名…`：按名字改，
//!   联机客户端用（新建的路标在服务端回话前编号可能对不上）。改名不许撞同维度的别的路标。
//! - `death x y z`：记死亡点，每维度只留最近 [`DEATH_KEEP`] 个；`death_hist x y z 0|1` 先把旧死亡点转普通路标（`1` 保留历史，`0` 仅留最近 [`DEATH_KEEP`] 个）；`clear_deaths` 清掉并返回个数。
//! - `home x y z`、`home_clear`：个人家的回退存储（个人家归领地域时不用）。

mod named;

use crate::{
    store, BOOK_MAX, DEATH_KEEP, DEATH_PREFIX, DEFAULT_DIM, DIM_MAX, GROUP_MAX, HOME_MAX, NAME_MAX,
};
use mw_items::tools_map_waypoints::{Pos, WaypointBook};
use mw_items::tools_map_waypoints_later::WpColor;
use std::collections::BTreeMap;
mod apply;

/// 路标除光柱与队伍标记之外的属性（来自管理器规则的并集）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Meta {
    /// 所在维度。
    pub dim: String,
    /// 是否启用（停用的不在地图与屏幕上显示）。
    pub enabled: bool,
    /// 颜色。
    pub color: WpColor,
    /// 图标编号。
    pub icon: u16,
    /// 是否死亡点。
    pub death: bool,
    /// 是否全局路标（为真始终可见；为假为局部路标，受渲染距离限制）。
    pub global: bool,
    /// 所属分组名；空串表示未分组。
    pub group: String,
}

impl Meta {
    pub(crate) fn new(dim: &str, death: bool) -> Self {
        Meta {
            dim: dim.to_owned(),
            enabled: true,
            color: WpColor::White,
            icon: 0,
            death,
            global: true,
            group: String::new(),
        }
    }
}

/// 全部玩家的状态，也是域快照。
#[derive(Clone, Debug, Default)]
pub struct WaypointsSnapshot {
    /// 各玩家的路标簿。
    pub books: BTreeMap<u64, WaypointBook>,
    /// 各玩家选作指南针目标的路标编号。
    pub selected: BTreeMap<u64, u32>,
    /// 各玩家各路标的属性，键与 `books` 里的编号一一对应。
    pub meta: BTreeMap<u64, BTreeMap<u32, Meta>>,
    /// 各玩家各维度的家（回退存储）。
    pub homes: BTreeMap<(u64, String), Pos>,
}

fn num<T: std::str::FromStr>(s: &str) -> Result<T, String> {
    s.parse().map_err(|_| "数字无效".to_string())
}

fn flag(s: &str) -> Result<bool, String> {
    match s {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err("开关只能是 0 或 1".into()),
    }
}

/// 名称清理：去掉控制字符、首尾空白，截到 [`NAME_MAX`] 字；空名返回 `None`。
fn clean(words: &[&str]) -> Option<String> {
    let name: String = words
        .join(" ")
        .chars()
        .filter(|c| !c.is_control())
        .take(NAME_MAX)
        .collect();
    let name = name.trim().to_string();
    (!name.is_empty()).then_some(name)
}

pub(crate) fn dim_ok(dim: &str) -> bool {
    !dim.is_empty() && dim.chars().count() <= DIM_MAX && !dim.contains(char::is_whitespace)
}

pub(crate) fn group_ok(group: &str) -> bool {
    !group.is_empty()
        && group != "-"
        && group.chars().count() <= GROUP_MAX
        && !group.contains(char::is_whitespace)
        && !group.chars().any(char::is_control)
}

pub(crate) fn clean_group(raw: &str) -> Result<String, String> {
    if raw == "-" || raw.is_empty() {
        return Ok(String::new());
    }
    if !group_ok(raw) {
        return Err("路标分组无效".into());
    }
    Ok(raw.to_owned())
}

pub(crate) fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

impl WaypointsSnapshot {
    /// 从存档字节读出；`None` 是空域。
    pub fn open(bytes: Option<&[u8]>) -> Result<Self, String> {
        bytes.map_or_else(|| Ok(Self::default()), store::load)
    }

    /// 写成存档字节。
    pub fn save(&self) -> Vec<u8> {
        store::save(self)
    }

    /// 只含 `player` 一人的副本，记到编号 `as_player` 名下；维度标识经 `dim` 换写。
    /// 服务端把某个玩家的路标发给它的客户端时用。
    pub fn extract(&self, player: u64, as_player: u64, dim: impl Fn(&str) -> String) -> Self {
        let mut out = Self::default();
        if let Some(book) = self.books.get(&player) {
            out.books.insert(as_player, book.clone());
        }
        if let Some(&id) = self.selected.get(&player) {
            out.selected.insert(as_player, id);
        }
        if let Some(meta) = self.meta.get(&player) {
            let mut meta = meta.clone();
            meta.values_mut().for_each(|m| m.dim = dim(&m.dim));
            out.meta.insert(as_player, meta);
        }
        let homes = self.homes.iter().filter(|((p, _), _)| *p == player);
        out.homes
            .extend(homes.map(|((_, d), pos)| ((as_player, dim(d)), *pos)));
        out
    }

    fn count(&self, player: u64) -> usize {
        self.books.get(&player).map_or(0, |b| b.all().len())
    }

    fn insert(&mut self, player: u64, name: &str, at: Pos, meta: Meta) -> u32 {
        let id = self.books.entry(player).or_default().add(name, at);
        self.meta.entry(player).or_default().insert(id, meta);
        id
    }

    fn drop_wp(&mut self, player: u64, id: u32) -> bool {
        let Some(book) = self.books.get_mut(&player) else {
            return false;
        };
        if !book.remove(id) {
            return false;
        }
        if let Some(m) = self.meta.get_mut(&player) {
            m.remove(&id);
        }
        if self.selected.get(&player) == Some(&id) {
            self.selected.remove(&player);
        }
        true
    }

    fn edit(&mut self, player: u64, id: u32, f: impl FnOnce(&mut Meta)) -> Result<Vec<u8>, String> {
        let m = self
            .meta
            .get_mut(&player)
            .and_then(|m| m.get_mut(&id))
            .ok_or("没有这个路标")?;
        f(m);
        Ok(Vec::new())
    }
}
