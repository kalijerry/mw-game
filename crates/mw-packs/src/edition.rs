//! 版本：完整版和轻量版共用一套机器、材料和代码，只在数据上不同。
//!
//! 完整版就是现有数据。轻量版在清单里多一个只带数据的包（[`Edition::manifest`]），
//! 随存档记录、进服握手核对；没有这条记录的世界是完整版。
//! 宿主在全部玩法包的物品和配方装完后调用 [`Edition::apply`]。
//! 数据写法见 `docs/guides/editions.md`。

use mw_items::{Catalog, DataError};
use mw_runtime::{PackDep, PackManifest, ENGINE_VERSION};

mod settings;
pub use settings::{Rules, Settings};

/// 一份配方差异：需要哪个玩法包（空串表示总是应用），以及差异内容。
type Overrides = (&'static str, &'static str);

/// 轻量版的配方差异，按顺序应用。新增主题文件在这里加一行。
const LIGHT_RECIPES: &[Overrides] = &[
    ("", include_str!("../data/editions/light/recipes/base.json")),
    (
        "machine",
        include_str!("../data/editions/light/recipes/opening.json"),
    ),
    (
        "vault",
        include_str!("../data/editions/light/recipes/vault.json"),
    ),
    (
        "machine",
        include_str!("../data/editions/light/recipes/materials.json"),
    ),
    (
        "machine",
        include_str!("../data/editions/light/recipes/machines.json"),
    ),
    (
        "machine",
        include_str!("../data/editions/light/recipes/ultimate.json"),
    ),
    (
        "farm",
        include_str!("../data/editions/light/recipes/ultimate_farm.json"),
    ),
    (
        "husbandry",
        include_str!("../data/editions/light/recipes/ultimate_husbandry.json"),
    ),
];

/// 轻量版的任务层，每个文件是一层任务书。新增章节文件在这里加一行。
const LIGHT_QUESTS: &[&str] = &[];

const LIGHT_MANIFEST: PackManifest = PackManifest {
    id: "edition_light",
    version: ENGINE_VERSION,
    engine_min: ENGINE_VERSION,
    // 差异会引用工业配方，也要靠工厂线把内容串起来，所以没开工业时不能选轻量版。
    deps: &[PackDep {
        id: "machine",
        min_version: ENGINE_VERSION,
    }],
    conflicts: &[],
    namespaces: &[],
    domains: &[],
};

/// 建世界时选定、之后不变的版本。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Edition {
    /// 完整版：长线、工序长。
    #[default]
    Full,
    /// 轻量版：配方短，自动化来得早。
    Light,
}

impl Edition {
    /// 全部版本，按界面上的排列顺序。
    pub const ALL: [Self; 2] = [Self::Full, Self::Light];

    /// 固定的文字标识，用在命令行参数和界面词条里。
    pub const fn id(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Light => "light",
        }
    }

    /// [`Edition::id`] 的反查。
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|e| e.id() == id)
    }

    /// 记进玩法包清单的条目；完整版没有。
    pub const fn manifest(self) -> Option<PackManifest> {
        match self {
            Self::Full => None,
            Self::Light => Some(LIGHT_MANIFEST),
        }
    }

    /// 从玩法包标识认版本：装配计划、存档记录和服务端下发的清单都用它。
    pub fn of_packs<'a>(ids: impl IntoIterator<Item = &'a str>) -> Self {
        let light = ids.into_iter().any(|id| id == LIGHT_MANIFEST.id);
        if light {
            Self::Light
        } else {
            Self::Full
        }
    }

    /// 本版本的任务层，叠在各玩法包的任务之后、世界自定义层之前。
    pub const fn quest_layers(self) -> &'static [&'static str] {
        match self {
            Self::Full => &[],
            Self::Light => LIGHT_QUESTS,
        }
    }

    /// 本版本的终局目标和规则开关。服务端和客户端读同一份。
    pub fn settings(self) -> &'static Settings {
        match self {
            Self::Full => settings::full(),
            Self::Light => settings::light(),
        }
    }

    /// 把本版本的配方差异打到 `catalog` 上。`enabled` 判断某个玩法包本局是否启用，
    /// 针对没启用的包的差异跳过。要在全部内置内容装完之后调用。
    pub fn apply(
        self,
        catalog: &mut Catalog,
        enabled: impl Fn(&str) -> bool,
    ) -> Result<(), DataError> {
        let list = match self {
            Self::Full => &[],
            Self::Light => LIGHT_RECIPES,
        };
        apply_list(list, catalog, enabled)
    }
}

fn apply_list(
    list: &[Overrides],
    catalog: &mut Catalog,
    enabled: impl Fn(&str) -> bool,
) -> Result<(), DataError> {
    list.iter()
        .filter(|(pack, _)| pack.is_empty() || enabled(pack))
        .try_for_each(|(_, json)| catalog.apply_overrides(json))
}

#[cfg(test)]
mod tests;
