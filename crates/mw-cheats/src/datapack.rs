//! 纯底座数据驱动包（Data Pack）清单标准、加载顺序叠加与事务化 `/reload` 状态机。
//!
//! 仅维护纯内存确定性规则（使用 `BTreeMap`/`BTreeSet` 保证遍历顺序一致），
//! 不依赖墙钟、自建线程、真实文件系统 I/O 或运行期动态库加载。

pub mod deps;
mod error;
pub mod reload;
pub mod tx;

pub use error::DataPackError;
pub use reload::{LoadedEntry, PackSnapshot, ReloadReport, ReloadableRegistry};

use std::collections::{BTreeMap, BTreeSet};

/// 当前支持的数据包清单格式版本号。
pub const CURRENT_PACK_FORMAT: u32 = 1;
/// 数据包标识符最大字节长度。
pub const MAX_PACK_ID_LEN: usize = 64;
/// 数据包资源条目标识符最大字节长度。
pub const MAX_ENTRY_ID_LEN: usize = 128;

/// 数据包可声明的资源分类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ResourceCategory {
    /// 方块、物品或实体标签。
    Tags,
    /// 合成与加工配方。
    Recipes,
    /// 战利品表。
    LootTables,
    /// 进度节点与树。
    Milestones,
    /// 指令函数。
    Functions,
    /// 条件谓词。
    Predicates,
    /// 群系、结构或维度生成参数覆盖。
    WorldgenOverrides,
}

impl ResourceCategory {
    /// 全部受支持的资源分类（顺序固定）。
    pub const ALL: [Self; 7] = [
        Self::Tags,
        Self::Recipes,
        Self::LootTables,
        Self::Milestones,
        Self::Functions,
        Self::Predicates,
        Self::WorldgenOverrides,
    ];

    /// 分类在清单与路径中的规范名称。
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Tags => "tags",
            Self::Recipes => "recipes",
            Self::LootTables => "loot_tables",
            Self::Milestones => "milestones",
            Self::Functions => "functions",
            Self::Predicates => "predicates",
            Self::WorldgenOverrides => "worldgen_overrides",
        }
    }

    /// 从规范名称解析分类。
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        match word {
            "tags" => Some(Self::Tags),
            "recipes" => Some(Self::Recipes),
            "loot_tables" => Some(Self::LootTables),
            "milestones" => Some(Self::Milestones),
            "functions" => Some(Self::Functions),
            "predicates" => Some(Self::Predicates),
            "worldgen_overrides" => Some(Self::WorldgenOverrides),
            _ => None,
        }
    }
}

/// 数据包清单元数据。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataPackManifest {
    /// 唯一包标识（仅允许小写字母、数字、下划线、连字符）。
    pub id: String,
    /// 清单格式版本号。
    pub format_version: u32,
    /// 面向玩家的简短描述。
    pub description: String,
    /// 是否启用该包。
    pub enabled: bool,
    /// 该包声明提供的资源分类集合。
    pub categories: BTreeSet<ResourceCategory>,
}

impl DataPackManifest {
    /// 校验包标识与格式版本兼容性。
    pub fn validate(&self, expected_format: u32) -> Result<(), DataPackError> {
        validate_pack_id(&self.id)?;
        if self.format_version != expected_format {
            return Err(DataPackError::InvalidFormatVersion {
                pack_id: self.id.clone(),
                found: self.format_version,
                expected: expected_format,
            });
        }
        Ok(())
    }
}

/// 数据包中的单条原始资源记录。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataPackEntry {
    /// 资源所属分类。
    pub category: ResourceCategory,
    /// 资源条目标识符（如 `core:stone_slab` 或 `custom/gear`）。
    pub id: String,
    /// 资源原始文本负载（由上层格式解析器解释）。
    pub payload: String,
}

/// 内存中的完整数据包定义。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataPack {
    /// 包清单元数据。
    pub manifest: DataPackManifest,
    /// 该包包含的全部资源条目。
    pub entries: Vec<DataPackEntry>,
}

impl DataPack {
    /// 校验清单及全部条目的标识符与分类声明。
    pub fn validate(&self, expected_format: u32) -> Result<(), DataPackError> {
        self.manifest.validate(expected_format)?;
        for entry in &self.entries {
            validate_entry_id(&entry.id)?;
            if !self.manifest.categories.contains(&entry.category) {
                return Err(DataPackError::UndeclaredCategory {
                    pack_id: self.manifest.id.clone(),
                    category: entry.category,
                });
            }
        }
        Ok(())
    }
}

/// 数据包加载顺序（从低优先级到高优先级，后者覆盖前者同名条目）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PackOrder {
    order: Vec<String>,
}

impl PackOrder {
    /// 根据给定的优先级顺序（低 -> 高）创建加载顺序。
    #[must_use]
    pub fn new(order: Vec<String>) -> Self {
        Self { order }
    }

    /// 返回配置的优先级列表（低 -> 高）。
    #[must_use]
    pub fn priorities(&self) -> &[String] {
        &self.order
    }

    /// 校验所有数据包无重复 ID、标识与版本合法，并按从低到高优先级返回启用的数据包。
    pub fn resolve<'a>(
        &self,
        packs: &'a [DataPack],
        expected_format: u32,
    ) -> Result<Vec<&'a DataPack>, DataPackError> {
        let mut by_id: BTreeMap<&str, &'a DataPack> = BTreeMap::new();
        for pack in packs {
            pack.manifest.validate(expected_format)?;
            if by_id.insert(pack.manifest.id.as_str(), pack).is_some() {
                return Err(DataPackError::DuplicatePackId(pack.manifest.id.clone()));
            }
        }

        let mut seen: BTreeSet<&str> = BTreeSet::new();
        let mut ordered: Vec<&'a DataPack> = Vec::with_capacity(by_id.len());
        for id in &self.order {
            if let Some(pack) = by_id.get(id.as_str()) {
                if seen.insert(pack.manifest.id.as_str()) && pack.manifest.enabled {
                    ordered.push(pack);
                }
            }
        }
        for (id, pack) in by_id {
            if seen.insert(id) && pack.manifest.enabled {
                ordered.push(pack);
            }
        }
        Ok(ordered)
    }
}

/// 校验数据包 ID 是否合法（非空、长度不超限、仅 `[a-z0-9_-]`）。
pub fn validate_pack_id(id: &str) -> Result<(), DataPackError> {
    let valid_chars =
        |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-');
    if id.is_empty() || id.len() > MAX_PACK_ID_LEN || !id.bytes().all(valid_chars) {
        return Err(DataPackError::InvalidPackId(id.to_owned()));
    }
    Ok(())
}

/// 校验资源条目标识符（支持 `namespace:path` 或 `path`，禁止空段、`..` 与非法字符）。
pub fn validate_entry_id(id: &str) -> Result<(), DataPackError> {
    if id.is_empty() || id.len() > MAX_ENTRY_ID_LEN {
        return Err(DataPackError::InvalidEntryId(id.to_owned()));
    }
    let valid_ns = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-');
    let valid_seg =
        |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-' | b'.');
    let path = match id.split_once(':') {
        Some((ns, rest)) => {
            if ns.is_empty() || !ns.bytes().all(valid_ns) || rest.contains(':') {
                return Err(DataPackError::InvalidEntryId(id.to_owned()));
            }
            rest
        }
        None => id,
    };
    if path.is_empty() {
        return Err(DataPackError::InvalidEntryId(id.to_owned()));
    }
    for seg in path.split('/') {
        if seg.is_empty() || seg == "." || seg == ".." || !seg.bytes().all(valid_seg) {
            return Err(DataPackError::InvalidEntryId(id.to_owned()));
        }
    }
    Ok(())
}
