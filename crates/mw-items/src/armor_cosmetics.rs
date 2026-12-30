//! 纹饰模板工作台复制配方规则与四件套护甲纹饰/染色紧凑编解码及渲染摘要。
//! 复用既有 [`TrimPattern`]/[`TrimMaterial`]/[`ArmorTrim`]/[`RgbColor`]/[`ArmorSlot`]，零新增依赖。

use serde::{Deserialize, Serialize};

use crate::armor::{ArmorSlot, ARMOR_KINDS, ARMOR_SLOTS};
use crate::armor_dye::RgbColor;
use crate::smithing_trim::{ArmorTrim, TrimMaterial, TrimPattern};

/// 附加数据中存放四槽护甲外观紧凑载荷的键名。
pub const ARMOR_COSMETICS_KEY: &str = "armor.cosmetics";
/// 紧凑二进制载荷版本号。
pub const ARMOR_COSMETICS_VERSION: u8 = 1;
/// 紧凑载荷最大字节数（2 字节头 + 4 槽 × (2 字节纹饰 + 3 字节染色)）。
pub const ARMOR_COSMETICS_MAX_BYTES: usize = 2 + ARMOR_SLOTS * 5;
/// 工作台复制纹饰模板默认产出的模板数量。
pub const TEMPLATE_DUPLICATE_OUTPUT_COUNT: u8 = 2;
/// 工作台复制纹饰模板默认消耗的催化晶体数量。
pub const TEMPLATE_DUPLICATE_CATALYST_COUNT: u8 = 7;
/// 工作台复制纹饰模板默认使用的催化晶体标识。
pub const TEMPLATE_DUPLICATE_CATALYST_KEY: &str = "base:deep_crystal";

const BACKING_BLOCKS: [&str; 18] = [
    "base:ash_slate",
    "base:sun_sandstone",
    "base:cobble_stone",
    "base:rift_basalt",
    "base:pale_prism",
    "base:reef_stone",
    "base:deep_slate",
    "base:chamber_brick",
    "base:ash_brick",
    "base:quarry_stone",
    "base:moss_stone",
    "base:hollow_slate",
    "base:forge_basalt",
    "base:granite_stone",
    "base:timber_plank",
    "base:shrine_stone",
    "base:copper_brick",
    "base:iron_slate",
];

/// 模板复制或外观紧凑载荷解码失败原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArmorCosmeticsError {
    /// 复制配方的催化晶体或垫底石材标识为空。
    EmptyRecipeField,
    /// 复制配方的催化晶体需求数量为 0。
    InvalidCatalystCount,
    /// 放入的纹饰模板与配方不匹配。
    TemplateMismatch,
    /// 放入的催化晶体标识与配方不匹配。
    CatalystMismatch,
    /// 放入的催化晶体数量与配方不匹配（期望值, 实际值）。
    CatalystCountMismatch(u8, u8),
    /// 放入的垫底石材标识与配方不匹配。
    BackingMismatch,
    /// 紧凑载荷长度不足。
    Truncated,
    /// 紧凑载荷存在未消费的多余字节。
    TrailingBytes,
    /// 紧凑载荷版本号不受支持。
    UnsupportedVersion(u8),
    /// 紧凑载荷中的纹饰模板下标越界。
    UnknownPatternIndex(u8),
    /// 紧凑载荷中的矿物色材下标越界。
    UnknownMaterialIndex(u8),
}

/// 工作台纹饰模板复制配方定义。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TemplateDuplicateRecipe<'a> {
    /// 目标纹饰模板。
    pub pattern: TrimPattern,
    /// 所需催化晶体标识。
    pub catalyst_key: &'a str,
    /// 所需催化晶体数量（须大于 0）。
    pub catalyst_count: u8,
    /// 所需垫底石材标识。
    pub backing_block_key: &'a str,
}

/// 工作台纹饰模板复制产出结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateDuplicateOutput {
    /// 复制产出的纹饰模板类型。
    pub pattern: TrimPattern,
    /// 复制产出数量（固定为 [`TEMPLATE_DUPLICATE_OUTPUT_COUNT`]）。
    pub count: u8,
}

/// 返回各纹饰模板对应的默认垫底石材标识。
pub const fn template_backing_block(pattern: TrimPattern) -> &'static str {
    BACKING_BLOCKS[pattern as usize]
}

/// 构造指定纹饰模板的默认工作台复制配方。
pub const fn default_duplicate_recipe(pattern: TrimPattern) -> TemplateDuplicateRecipe<'static> {
    TemplateDuplicateRecipe {
        pattern,
        catalyst_key: TEMPLATE_DUPLICATE_CATALYST_KEY,
        catalyst_count: TEMPLATE_DUPLICATE_CATALYST_COUNT,
        backing_block_key: template_backing_block(pattern),
    }
}

/// 校验工作台纹饰模板复制输入并返回 2 枚模板产出。
pub fn duplicate_trim_template(
    recipe: &TemplateDuplicateRecipe<'_>,
    template: TrimPattern,
    catalyst_key: &str,
    catalyst_count: u8,
    backing_block_key: &str,
) -> Result<TemplateDuplicateOutput, ArmorCosmeticsError> {
    use ArmorCosmeticsError as E;
    match () {
        _ if recipe.catalyst_key.is_empty() || recipe.backing_block_key.is_empty() => {
            Err(E::EmptyRecipeField)
        }
        _ if recipe.catalyst_count == 0 => Err(E::InvalidCatalystCount),
        _ if template != recipe.pattern => Err(E::TemplateMismatch),
        _ if catalyst_key != recipe.catalyst_key => Err(E::CatalystMismatch),
        _ if catalyst_count != recipe.catalyst_count => Err(E::CatalystCountMismatch(
            recipe.catalyst_count,
            catalyst_count,
        )),
        _ if backing_block_key != recipe.backing_block_key => Err(E::BackingMismatch),
        _ => Ok(TemplateDuplicateOutput {
            pattern: template,
            count: TEMPLATE_DUPLICATE_OUTPUT_COUNT,
        }),
    }
}

/// 单个护甲槽位的外观载荷（纹饰 + 染色）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ArmorSlotCosmetics {
    /// 可选的盔甲纹饰。
    pub trim: Option<ArmorTrim>,
    /// 可选的自由混色 RGB 染色。
    pub dye: Option<RgbColor>,
}

/// 四槽护甲（头、胸、腿、靴）外观载荷集合。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ArmorCosmeticSet {
    /// 按 [`ARMOR_KINDS`] 固定顺序存放的四槽外观。
    pub slots: [ArmorSlotCosmetics; ARMOR_SLOTS],
}

/// 给渲染侧提供的单槽位确定性色值与纹饰摘要。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SlotRenderSummary {
    /// 对应护甲槽位。
    pub slot: ArmorSlot,
    /// 护甲主体染色 RGB（未染色时为 `None`）。
    pub dye_rgb: Option<[u8; 3]>,
    /// 纹饰模板（未套用纹饰时为 `None`）。
    pub trim_pattern: Option<TrimPattern>,
    /// 纹饰矿物色材（未套用纹饰时为 `None`）。
    pub trim_material: Option<TrimMaterial>,
    /// 纹饰代表 RGB 色值（来自 [`TrimMaterial::palette_rgb`]）。
    pub trim_rgb: Option<[u8; 3]>,
    /// 该槽位是否存在任意纹饰或染色数据。
    pub has_cosmetics: bool,
}

impl SlotRenderSummary {
    /// 从槽位标识与外观载荷生成确定性渲染摘要。
    pub const fn from_slot(slot: ArmorSlot, c: ArmorSlotCosmetics) -> Self {
        let dye_rgb = match c.dye {
            Some(rgb) => Some(rgb.to_bytes()),
            None => None,
        };
        let (trim_pattern, trim_material, trim_rgb) = match c.trim {
            Some(t) => (
                Some(t.pattern),
                Some(t.material),
                Some(t.material.palette_rgb()),
            ),
            None => (None, None, None),
        };
        Self {
            slot,
            dye_rgb,
            trim_pattern,
            trim_material,
            trim_rgb,
            has_cosmetics: c.trim.is_some() || c.dye.is_some(),
        }
    }
}

impl ArmorCosmeticSet {
    /// 构造全空四槽外观集合。
    pub const fn empty() -> Self {
        Self {
            slots: [ArmorSlotCosmetics {
                trim: None,
                dye: None,
            }; ARMOR_SLOTS],
        }
    }

    /// 读取指定槽位的外观载荷。
    pub const fn get(&self, slot: ArmorSlot) -> ArmorSlotCosmetics {
        self.slots[slot as usize]
    }

    /// 设置指定槽位的完整外观载荷。
    pub fn set(&mut self, slot: ArmorSlot, cosmetics: ArmorSlotCosmetics) {
        self.slots[slot as usize] = cosmetics;
    }

    /// 仅更新指定槽位的纹饰。
    pub fn set_trim(&mut self, slot: ArmorSlot, trim: Option<ArmorTrim>) {
        self.slots[slot as usize].trim = trim;
    }

    /// 仅更新指定槽位的染色。
    pub fn set_dye(&mut self, slot: ArmorSlot, dye: Option<RgbColor>) {
        self.slots[slot as usize].dye = dye;
    }

    /// 判断四个槽位是否全部为空。
    pub fn is_empty(&self) -> bool {
        self.slots
            .iter()
            .all(|s| s.trim.is_none() && s.dye.is_none())
    }

    /// 生成四槽护甲的确定性渲染摘要数组（顺序同 [`ARMOR_KINDS`]）。
    pub const fn render_summary(&self) -> [SlotRenderSummary; ARMOR_SLOTS] {
        [
            SlotRenderSummary::from_slot(ARMOR_KINDS[0], self.slots[0]),
            SlotRenderSummary::from_slot(ARMOR_KINDS[1], self.slots[1]),
            SlotRenderSummary::from_slot(ARMOR_KINDS[2], self.slots[2]),
            SlotRenderSummary::from_slot(ARMOR_KINDS[3], self.slots[3]),
        ]
    }

    /// 编码为 `[version: u8, flags: u8, slot_payloads...]`；每槽 2 位：低位纹饰(2B)，高位染色(3B)。
    pub fn encode_compact(&self) -> Vec<u8> {
        let (mut flags, mut out) = (0u8, Vec::with_capacity(ARMOR_COSMETICS_MAX_BYTES));
        out.extend_from_slice(&[ARMOR_COSMETICS_VERSION, 0]);
        for (i, slot) in self.slots.iter().enumerate() {
            if let Some(t) = slot.trim {
                flags |= 1 << (i * 2);
                out.extend_from_slice(&[t.pattern as u8, t.material as u8]);
            }
            if let Some(d) = slot.dye {
                flags |= 1 << (i * 2 + 1);
                out.extend_from_slice(&d.to_bytes());
            }
        }
        out[1] = flags;
        out
    }

    /// 解码紧凑二进制载荷，严格拒绝版本不符、截断、越界下标与多余尾字节。
    pub fn decode_compact(bytes: &[u8]) -> Result<Self, ArmorCosmeticsError> {
        if bytes.len() < 2 {
            return Err(ArmorCosmeticsError::Truncated);
        }
        if bytes[0] != ARMOR_COSMETICS_VERSION {
            return Err(ArmorCosmeticsError::UnsupportedVersion(bytes[0]));
        }
        let (flags, mut cur, mut set) = (bytes[1], 2usize, Self::empty());
        for i in 0..ARMOR_SLOTS {
            if (flags & (1 << (i * 2))) != 0 {
                if cur + 2 > bytes.len() {
                    return Err(ArmorCosmeticsError::Truncated);
                }
                let (p_idx, m_idx) = (bytes[cur], bytes[cur + 1]);
                cur += 2;
                let pattern = *TrimPattern::ALL
                    .get(usize::from(p_idx))
                    .ok_or(ArmorCosmeticsError::UnknownPatternIndex(p_idx))?;
                let material = *TrimMaterial::ALL
                    .get(usize::from(m_idx))
                    .ok_or(ArmorCosmeticsError::UnknownMaterialIndex(m_idx))?;
                set.slots[i].trim = Some(ArmorTrim::new(pattern, material));
            }
            if (flags & (1 << (i * 2 + 1))) != 0 {
                if cur + 3 > bytes.len() {
                    return Err(ArmorCosmeticsError::Truncated);
                }
                set.slots[i].dye = Some(RgbColor::new(bytes[cur], bytes[cur + 1], bytes[cur + 2]));
                cur += 3;
            }
        }
        if cur != bytes.len() {
            return Err(ArmorCosmeticsError::TrailingBytes);
        }
        Ok(set)
    }
}
