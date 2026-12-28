//! 版本：完整版、轻量版和空岛版共用一套机器、材料和代码，只在数据上不同。
//!
//! 完整版就是现有数据。轻量版和空岛版在清单里多一个只带数据的包（[`Edition::manifest`]），
//! 随存档记录、进服握手核对；没有这条记录的世界是完整版。
//! 宿主在全部玩法包的物品和配方装完后调用 [`Edition::apply`]。
//! 数据写法见 `docs/guides/editions.md`。

use std::sync::OnceLock;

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
        include_str!("../data/editions/light/recipes/driveworks.json"),
    ),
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
        "magic",
        include_str!("../data/editions/light/recipes/magic.json"),
    ),
    (
        "machine",
        include_str!("../data/editions/light/recipes/bio.json"),
    ),
    (
        "machine",
        include_str!("../data/editions/light/recipes/combat.json"),
    ),
    (
        "machine",
        include_str!("../data/editions/light/recipes/ultimate.json"),
    ),
    (
        "magic",
        include_str!("../data/editions/light/recipes/ultimate_magic.json"),
    ),
    (
        "farm",
        include_str!("../data/editions/light/recipes/ultimate_farm.json"),
    ),
    (
        "husbandry",
        include_str!("../data/editions/light/recipes/ultimate_husbandry.json"),
    ),
    (
        "machine",
        include_str!("../data/editions/light/recipes/hammer.json"),
    ),
    (
        "machine",
        include_str!("../data/editions/light/recipes/dense.json"),
    ),
    (
        "endgame",
        include_str!("../data/editions/light/recipes/station.json"),
    ),
    (
        "machine",
        include_str!("../data/editions/light/recipes/eras.json"),
    ),
    // 完整版改走恒温总装的六档部件，轻量版在这里保留原来的组件线做法。
    (
        "machine",
        include_str!("../data/editions/light/recipes/refractory.json"),
    ),
];

/// 空岛版在轻量版差异之后再打的差异，按顺序应用。
const SKY_RECIPES: &[Overrides] = &[
    (
        "machine",
        include_str!("../data/editions/sky/recipes/start.json"),
    ),
    (
        "machine",
        include_str!("../data/editions/sky/recipes/sieve.json"),
    ),
    (
        "machine",
        include_str!("../data/editions/sky/recipes/gate.json"),
    ),
    (
        "machine",
        include_str!("../data/editions/sky/recipes/final.json"),
    ),
];

/// 轻量版的任务层：`data/editions/light/quests/` 下每个文件一层，按文件名排序，由构建脚本收集。
/// `00_reset.json` 排在最前，丢掉完整版的默认任务。
const LIGHT_QUESTS: &str = include_str!(concat!(env!("OUT_DIR"), "/light_quests.json"));

const SKY_QUESTS: &str = include_str!(concat!(env!("OUT_DIR"), "/sky_quests.json"));

/// 拆出每一层的文字。构建时只拼接不校验，内容写错由 [`Edition::quest_layers`] 的调用方读层时报出。
fn light_quests() -> &'static [String] {
    static LAYERS: OnceLock<Vec<String>> = OnceLock::new();
    LAYERS.get_or_init(|| split_layers(LIGHT_QUESTS))
}

fn sky_quests() -> &'static [String] {
    static LAYERS: OnceLock<Vec<String>> = OnceLock::new();
    LAYERS.get_or_init(|| split_layers(SKY_QUESTS))
}

fn split_layers(joined: &str) -> Vec<String> {
    serde_json::from_str::<Vec<serde_json::Value>>(joined)
        .map(|layers| layers.iter().map(ToString::to_string).collect())
        // 整段读不出时原样交出去，读层时会报错，不会悄悄变成没有任务。
        .unwrap_or_else(|_| vec![joined.to_owned()])
}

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

const SKY_MANIFEST: PackManifest = PackManifest {
    id: "edition_sky",
    ..LIGHT_MANIFEST
};

/// 建世界时选定、之后不变的版本。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Edition {
    /// 完整版：长线、工序长。
    #[default]
    Full,
    /// 轻量版：配方短，自动化来得早。
    Light,
    /// 空岛版：虚空起始岛，轻量版配方再加筛矿和起步配方。
    Sky,
}

impl Edition {
    /// 全部版本，按界面上的排列顺序。
    pub const ALL: [Self; 3] = [Self::Full, Self::Light, Self::Sky];

    /// 固定的文字标识，用在命令行参数和界面词条里。
    pub const fn id(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Light => "light",
            Self::Sky => "sky",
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
            Self::Sky => Some(SKY_MANIFEST),
        }
    }

    /// 从玩法包标识认版本：装配计划、存档记录和服务端下发的清单都用它。
    pub fn of_packs<'a>(ids: impl IntoIterator<Item = &'a str>) -> Self {
        ids.into_iter()
            .find_map(|id| {
                Self::ALL
                    .into_iter()
                    .find(|e| e.manifest().is_some_and(|m| m.id == id))
            })
            .unwrap_or_default()
    }

    /// 本版本的任务层，叠在各玩法包的任务之后、世界自定义层之前。
    pub fn quest_layers(self) -> &'static [String] {
        match self {
            Self::Full => &[],
            Self::Light => light_quests(),
            Self::Sky => sky_quests(),
        }
    }

    /// 本版本的终局目标和规则开关。服务端和客户端读同一份。
    pub fn settings(self) -> &'static Settings {
        match self {
            Self::Full => settings::full(),
            Self::Light => settings::light(),
            Self::Sky => settings::sky(),
        }
    }

    /// 把本版本的配方差异打到 `catalog` 上。`enabled` 判断某个玩法包本局是否启用，
    /// 针对没启用的包的差异跳过。要在全部内置内容装完之后调用。
    pub fn apply(
        self,
        catalog: &mut Catalog,
        enabled: impl Fn(&str) -> bool,
    ) -> Result<(), DataError> {
        let (first, then): (&[Overrides], &[Overrides]) = match self {
            Self::Full => (&[], &[]),
            Self::Light => (LIGHT_RECIPES, &[]),
            Self::Sky => (LIGHT_RECIPES, SKY_RECIPES),
        };
        apply_list(first, catalog, &enabled)?;
        apply_list(then, catalog, &enabled)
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
