//! 锻造台升阶配方与盔甲纹饰模板目录（纯数据规则，零新增依赖）。
//!
//! 全部运算为确定性纯整数逻辑，无时钟、无线程；单机与独立服务端共用。

use serde::{Deserialize, Serialize};

mod station;
mod upgrade;

pub use station::{
    apply_armor_trim, execute_smithing, execute_smithing_with_mode, parse_trim_material_item_key,
    parse_trim_template_item_key, preview_smithing, preview_smithing_with_mode,
    trim_material_item_key, trim_template_item_key, SmithingInput, SmithingOperation,
    SmithingReject, SmithingResult, SmithingSlotConsume, TRIM_MATERIAL_PREFIX,
    TRIM_TEMPLATE_PREFIX,
};
pub use upgrade::{apply_smithing_upgrade, upgrade_durability_damage, GearSnapshot, UpgradeRecipe};

/// 附加数据中存放盔甲纹饰编码的键名（UTF-8 `"<pattern>:<material>"`）。
pub const ARMOR_TRIM_KEY: &str = "armor.trim";

/// 盔甲纹饰模板枚举（18 种自有独立命名纹饰）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrimPattern {
    /// 要塞纹饰。
    Bastion,
    /// 沙丘纹饰。
    Dune,
    /// 海岸纹饰。
    Coast,
    /// 裂谷纹饰。
    Rift,
    /// 尖塔纹饰。
    Spire,
    /// 潮汐纹饰。
    Tide,
    /// 守望纹饰。
    Ward,
    /// 密库纹饰。
    Vault,
    /// 烽燧纹饰。
    Beacon,
    /// 采石纹饰。
    Quarry,
    /// 沉渊纹饰。
    Sunken,
    /// 空谷纹饰。
    Hollow,
    /// 锻炉纹饰。
    Forge,
    /// 峰顶纹饰。
    Summit,
    /// 冠层纹饰。
    Canopy,
    /// 神祠纹饰。
    Shrine,
    /// 回廊纹饰。
    Circuit,
    /// 盾纹纹饰。
    Aegis,
}

impl TrimPattern {
    /// 全部 18 种纹饰模板的固定顺序表。
    pub const ALL: [Self; 18] = [
        Self::Bastion,
        Self::Dune,
        Self::Coast,
        Self::Rift,
        Self::Spire,
        Self::Tide,
        Self::Ward,
        Self::Vault,
        Self::Beacon,
        Self::Quarry,
        Self::Sunken,
        Self::Hollow,
        Self::Forge,
        Self::Summit,
        Self::Canopy,
        Self::Shrine,
        Self::Circuit,
        Self::Aegis,
    ];

    /// 返回稳定小写 `slug` 标识。
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Bastion => "bastion",
            Self::Dune => "dune",
            Self::Coast => "coast",
            Self::Rift => "rift",
            Self::Spire => "spire",
            Self::Tide => "tide",
            Self::Ward => "ward",
            Self::Vault => "vault",
            Self::Beacon => "beacon",
            Self::Quarry => "quarry",
            Self::Sunken => "sunken",
            Self::Hollow => "hollow",
            Self::Forge => "forge",
            Self::Summit => "summit",
            Self::Canopy => "canopy",
            Self::Shrine => "shrine",
            Self::Circuit => "circuit",
            Self::Aegis => "aegis",
        }
    }

    /// 由 `slug` 解析纹饰模板，未知标识返回 `None`。
    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.slug() == slug)
    }
}

/// 盔甲纹饰矿物色材枚举（11 种自有矿物色材）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrimMaterial {
    /// 石英岩色材。
    Quartzite,
    /// 铁素体色材。
    Ferrite,
    /// 炽合金色材。
    PyroAlloy,
    /// 灰岩色材。
    Ashstone,
    /// 晨金色材。
    SunGold,
    /// 铜绿色材。
    Verdigris,
    /// 蔚蓝石色材。
    Azureite,
    /// 灵晶色材。
    AetherCrystal,
    /// 渊板色材。
    VoidSlate,
    /// 红铜锭色材。
    CopperIngot,
    /// 琥珀松脂色材。
    ResinAmber,
}

impl TrimMaterial {
    /// 全部 11 种矿物色材的固定顺序表。
    pub const ALL: [Self; 11] = [
        Self::Quartzite,
        Self::Ferrite,
        Self::PyroAlloy,
        Self::Ashstone,
        Self::SunGold,
        Self::Verdigris,
        Self::Azureite,
        Self::AetherCrystal,
        Self::VoidSlate,
        Self::CopperIngot,
        Self::ResinAmber,
    ];

    /// 返回稳定小写 `slug` 标识。
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Quartzite => "quartzite",
            Self::Ferrite => "ferrite",
            Self::PyroAlloy => "pyro_alloy",
            Self::Ashstone => "ashstone",
            Self::SunGold => "sun_gold",
            Self::Verdigris => "verdigris",
            Self::Azureite => "azureite",
            Self::AetherCrystal => "aether_crystal",
            Self::VoidSlate => "void_slate",
            Self::CopperIngot => "copper_ingot",
            Self::ResinAmber => "resin_amber",
        }
    }

    /// 由 `slug` 解析矿物色材，未知标识返回 `None`。
    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.slug() == slug)
    }

    /// 返回该色材对应的代表 RGB 配色，供渲染与界面预览共用。
    pub const fn palette_rgb(self) -> [u8; 3] {
        match self {
            Self::Quartzite => [0xE3, 0xDF, 0xD8],
            Self::Ferrite => [0xBC, 0xC2, 0xC7],
            Self::PyroAlloy => [0x4B, 0x43, 0x48],
            Self::Ashstone => [0x9C, 0x3A, 0x32],
            Self::SunGold => [0xDE, 0xB1, 0x2D],
            Self::Verdigris => [0x11, 0xA0, 0x6B],
            Self::Azureite => [0x2C, 0xB6, 0xD4],
            Self::AetherCrystal => [0x9A, 0x5C, 0xC6],
            Self::VoidSlate => [0x2A, 0x32, 0x5E],
            Self::CopperIngot => [0xB4, 0x68, 0x4D],
            Self::ResinAmber => [0xEB, 0x8F, 0x2F],
        }
    }
}

/// 盔甲纹饰载荷，绑定一个合法的纹饰模板与矿物色材。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ArmorTrim {
    /// 纹饰模板。
    pub pattern: TrimPattern,
    /// 矿物色材。
    pub material: TrimMaterial,
}

/// 纹饰解析或锻造台升阶失败原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SmithingError {
    /// 未知的纹饰模板 `slug`。
    UnknownPattern(String),
    /// 未知的矿物色材 `slug`。
    UnknownMaterial(String),
    /// 纹饰编码格式非法（须为 `"<pattern>:<material>"`）。
    InvalidTrimFormat,
    /// 锻造配方模板、基础装备或催化剂标识为空。
    EmptyRecipeField,
    /// 放入的模板与配方要求不匹配。
    TemplateMismatch,
    /// 放入的催化剂合金与配方要求不匹配。
    CatalystMismatch,
    /// 放入的基础装备与配方要求不匹配。
    BaseItemMismatch,
    /// 目标升阶装备最大耐久为 0。
    ZeroOutputDurability,
}

impl ArmorTrim {
    /// 构造纹饰载荷。
    pub const fn new(pattern: TrimPattern, material: TrimMaterial) -> Self {
        Self { pattern, material }
    }

    /// 通过 `slug` 校验并构造纹饰载荷。
    pub fn try_from_slugs(pattern: &str, material: &str) -> Result<Self, SmithingError> {
        let p = TrimPattern::from_slug(pattern)
            .ok_or_else(|| SmithingError::UnknownPattern(pattern.to_owned()))?;
        let m = TrimMaterial::from_slug(material)
            .ok_or_else(|| SmithingError::UnknownMaterial(material.to_owned()))?;
        Ok(Self {
            pattern: p,
            material: m,
        })
    }

    /// 编码为 `"<pattern>:<material>"` 文本。
    pub fn encode(self) -> String {
        format!("{}:{}", self.pattern.slug(), self.material.slug())
    }

    /// 从 `"<pattern>:<material>"` 文本解码并校验合法性。
    pub fn decode(raw: &str) -> Result<Self, SmithingError> {
        let (pattern, material) = raw
            .split_once(':')
            .ok_or(SmithingError::InvalidTrimFormat)?;
        if material.contains(':') {
            return Err(SmithingError::InvalidTrimFormat);
        }
        Self::try_from_slugs(pattern, material)
    }

    /// 编码为 UTF-8 字节串。
    pub fn to_bytes(self) -> Vec<u8> {
        self.encode().into_bytes()
    }

    /// 从 UTF-8 字节串解码并校验合法性。
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, SmithingError> {
        let raw = std::str::from_utf8(bytes).map_err(|_| SmithingError::InvalidTrimFormat)?;
        Self::decode(raw)
    }
}
