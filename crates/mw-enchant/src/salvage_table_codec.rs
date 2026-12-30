//! 拆解回收映射表（`SRM1`）的确定性二进制编解码与校验。
//!
//! 布局（小端）：
//! - Header（7 字节）：`magic[4] = "SRM1"`、`version: u8 = 1`、`count: u16`
//! - 每条记录（按 `item_id` 严格升序）：`item_id_len: u16`、`item_id_utf8`、
//!   `material_id_len: u16`、`material_id_utf8`、`craft_material_cost: u32`、
//!   `recycle_rate_permille: u16`

use crate::loot_filter::Rarity;
use crate::salvage::{SalvageSpec, MAX_SALVAGE_MATERIAL_PERMILLE};
use crate::types::{EnchantData, EnchantError};

/// 拆解回收映射表编码魔数（`SRM1`）。
pub const SALVAGE_TABLE_MAGIC: [u8; 4] = *b"SRM1";
/// 拆解回收映射表编码格式版本号。
pub const SALVAGE_TABLE_CODEC_VERSION: u8 = 1;
/// 单份拆解回收映射表允许的最大条目数。
pub const MAX_SALVAGE_RULES: usize = 256;
/// 单份拆解回收映射表编码后的最大字节数。
pub const MAX_SALVAGE_TABLE_BYTES: usize = 16 * 1024;

const SALVAGE_HEADER_LEN: usize = 7;

/// 单条装备到基础材料的拆解回收映射记录。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SalvageRecycleRule {
    /// 装备物品 ID（如 `"iron_pickaxe"`）。
    pub item_id: String,
    /// 拆解产出的基础材料 ID（如 `"iron_ingot"`）。
    pub material_id: String,
    /// 合成单件满耐久该装备所消耗的基础材料数量。
    pub craft_material_cost: u32,
    /// 基础材料回收率千分比（必须 `<= MAX_SALVAGE_MATERIAL_PERMILLE`）。
    pub recycle_rate_permille: u16,
}

impl SalvageRecycleRule {
    /// 构造供批量拆解规划器使用的 [`SalvageSpec`]。
    pub fn to_spec<'a>(
        &'a self,
        durability_permille: u16,
        rarity: Rarity,
        enchants: &'a EnchantData,
        quantity: u32,
    ) -> SalvageSpec<'a> {
        SalvageSpec {
            material_id: &self.material_id,
            craft_material_cost: self.craft_material_cost,
            durability_permille,
            rarity,
            enchants,
            quantity,
            recycle_rate_permille: self.recycle_rate_permille,
        }
    }
}

/// 按 `item_id` 唯一索引的拆解回收映射表。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SalvageRecycleTable {
    /// 回收映射记录（编码时按 `item_id` 严格升序输出）。
    pub entries: Vec<SalvageRecycleRule>,
}

impl SalvageRecycleTable {
    /// 按 `item_id` 查询对应的拆解回收记录（若表已按 `item_id` 升序则使用二分查找）。
    pub fn lookup(&self, item_id: &str) -> Option<&SalvageRecycleRule> {
        if self.entries.windows(2).all(|w| w[0].item_id < w[1].item_id) {
            self.entries
                .binary_search_by(|r| r.item_id.as_str().cmp(item_id))
                .ok()
                .map(|idx| &self.entries[idx])
        } else {
            self.entries.iter().find(|r| r.item_id == item_id)
        }
    }
}

/// 校验拆解回收映射表的条目数、ID 合法性、唯一性与反刷料回收率上限。
pub fn validate_salvage_table(table: &SalvageRecycleTable) -> Result<(), EnchantError> {
    if table.entries.len() > MAX_SALVAGE_RULES {
        return Err(EnchantError::MalformedEncoding("拆解映射条目超限"));
    }
    let mut ids: Vec<&str> = Vec::with_capacity(table.entries.len());
    for entry in &table.entries {
        if entry.item_id.is_empty() || entry.item_id.len() > u16::MAX as usize {
            return Err(EnchantError::MalformedEncoding("拆解物品 ID 长度无效"));
        }
        if entry.material_id.is_empty() || entry.material_id.len() > u16::MAX as usize {
            return Err(EnchantError::MalformedEncoding("拆解材料 ID 长度无效"));
        }
        if entry.recycle_rate_permille > MAX_SALVAGE_MATERIAL_PERMILLE {
            return Err(EnchantError::MalformedEncoding("拆解回收率超过安全上限"));
        }
        ids.push(&entry.item_id);
    }
    ids.sort_unstable();
    if ids.windows(2).any(|w| w[0] == w[1]) {
        return Err(EnchantError::MalformedEncoding("拆解物品 ID 重复"));
    }
    Ok(())
}

/// 把 [`SalvageRecycleTable`] 规范编码为确定性 `SRM1` 二进制字节（与输入顺序无关）。
pub fn encode_salvage_table(table: &SalvageRecycleTable) -> Result<Vec<u8>, EnchantError> {
    validate_salvage_table(table)?;
    let mut entries = table.entries.clone();
    entries.sort_by(|a, b| a.item_id.cmp(&b.item_id));
    let mut out = Vec::with_capacity(SALVAGE_HEADER_LEN + entries.len() * 24);
    out.extend_from_slice(&SALVAGE_TABLE_MAGIC);
    out.push(SALVAGE_TABLE_CODEC_VERSION);
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    for entry in &entries {
        out.extend_from_slice(&(entry.item_id.len() as u16).to_le_bytes());
        out.extend_from_slice(entry.item_id.as_bytes());
        out.extend_from_slice(&(entry.material_id.len() as u16).to_le_bytes());
        out.extend_from_slice(entry.material_id.as_bytes());
        out.extend_from_slice(&entry.craft_material_cost.to_le_bytes());
        out.extend_from_slice(&entry.recycle_rate_permille.to_le_bytes());
        if out.len() > MAX_SALVAGE_TABLE_BYTES {
            return Err(EnchantError::MalformedEncoding("拆解映射编码字节超限"));
        }
    }
    Ok(out)
}

/// 从 `SRM1` 二进制字节解码并校验 [`SalvageRecycleTable`]。
pub fn decode_salvage_table(bytes: &[u8]) -> Result<SalvageRecycleTable, EnchantError> {
    if bytes.len() < SALVAGE_HEADER_LEN || bytes.len() > MAX_SALVAGE_TABLE_BYTES {
        return Err(EnchantError::MalformedEncoding("拆解映射长度越界"));
    }
    if bytes[0..4] != SALVAGE_TABLE_MAGIC {
        return Err(EnchantError::MalformedEncoding("拆解映射魔数不匹配"));
    }
    if bytes[4] != SALVAGE_TABLE_CODEC_VERSION {
        return Err(EnchantError::MalformedEncoding("拆解映射版本不支持"));
    }
    let count = u16::from_le_bytes([bytes[5], bytes[6]]) as usize;
    if count > MAX_SALVAGE_RULES {
        return Err(EnchantError::MalformedEncoding("拆解映射条目超限"));
    }
    let mut pos = SALVAGE_HEADER_LEN;
    let mut entries = Vec::with_capacity(count);
    for _ in 0..count {
        let item_id = read_str(bytes, &mut pos, "拆解物品 ID 截断")?;
        let material_id = read_str(bytes, &mut pos, "拆解材料 ID 截断")?;
        if pos + 6 > bytes.len() {
            return Err(EnchantError::MalformedEncoding("拆解映射数值字段截断"));
        }
        let craft_material_cost =
            u32::from_le_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]]);
        let recycle_rate_permille = u16::from_le_bytes([bytes[pos + 4], bytes[pos + 5]]);
        pos += 6;
        if recycle_rate_permille > MAX_SALVAGE_MATERIAL_PERMILLE {
            return Err(EnchantError::MalformedEncoding("拆解回收率超过安全上限"));
        }
        if entries
            .last()
            .is_some_and(|prev: &SalvageRecycleRule| prev.item_id >= item_id)
        {
            return Err(EnchantError::MalformedEncoding("拆解物品 ID 未严格升序"));
        }
        entries.push(SalvageRecycleRule {
            item_id,
            material_id,
            craft_material_cost,
            recycle_rate_permille,
        });
    }
    if pos != bytes.len() {
        return Err(EnchantError::MalformedEncoding("拆解映射存在多余尾字节"));
    }
    Ok(SalvageRecycleTable { entries })
}

fn read_str(bytes: &[u8], pos: &mut usize, err: &'static str) -> Result<String, EnchantError> {
    if *pos + 2 > bytes.len() {
        return Err(EnchantError::MalformedEncoding(err));
    }
    let len = u16::from_le_bytes([bytes[*pos], bytes[*pos + 1]]) as usize;
    *pos += 2;
    if len == 0 || *pos + len > bytes.len() {
        return Err(EnchantError::MalformedEncoding(err));
    }
    let s = std::str::from_utf8(&bytes[*pos..*pos + len])
        .map_err(|_| EnchantError::MalformedEncoding("拆解映射字段非法 UTF-8"))?
        .to_owned();
    *pos += len;
    Ok(s)
}
