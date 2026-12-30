//! 掉落物自动分拣策略（`LFP1`）的确定性二进制编解码与校验。
//!
//! 布局（小端，固定定长规则记录）：
//! - Header（8 字节）：`magic[4] = "LFP1"`、`version: u8 = 1`、`flags: u8`（bit 0 = `protect_locked`）、
//!   `default_action: u8`、`rule_count: u8`
//! - 每条规则（11 字节）：`presence_mask: u8`、`action: u8`、`category: u8`、`min_rarity: u8`、
//!   `max_rarity: u8`、`min_enchants: u8`、`max_enchants: u8`、`min_durability_permille: u16`、
//!   `max_durability_permille: u16`

use crate::loot_filter::{FilterRule, LootCategory, LootFilterPolicy, Rarity, SortAction};
use crate::types::EnchantError;

/// 分拣策略编码魔数（`LFP1`）。
pub const LOOT_FILTER_MAGIC: [u8; 4] = *b"LFP1";
/// 分拣策略编码格式版本号。
pub const LOOT_FILTER_CODEC_VERSION: u8 = 1;
/// 单份分拣策略允许的最大规则条数。
pub const MAX_FILTER_RULES: usize = 64;
/// 单份分拣策略编码后的最大字节数。
pub const MAX_POLICY_BYTES: usize = 2048;

const DURABILITY_MAX_PERMILLE: u16 = 1000;
const FILTER_HEADER_LEN: usize = 8;
const FILTER_RULE_LEN: usize = 11;

/// 校验单条分拣规则的上下界与耐久千分比范围。
pub fn validate_filter_rule(rule: &FilterRule) -> Result<(), EnchantError> {
    if let (Some(min_r), Some(max_r)) = (rule.min_rarity, rule.max_rarity) {
        if min_r > max_r {
            return Err(EnchantError::MalformedEncoding("稀有度范围上下界倒置"));
        }
    }
    if let (Some(min_e), Some(max_e)) = (rule.min_enchants, rule.max_enchants) {
        if min_e > max_e {
            return Err(EnchantError::MalformedEncoding("词条数量范围上下界倒置"));
        }
    }
    if rule
        .min_durability_permille
        .is_some_and(|d| d > DURABILITY_MAX_PERMILLE)
        || rule
            .max_durability_permille
            .is_some_and(|d| d > DURABILITY_MAX_PERMILLE)
    {
        return Err(EnchantError::MalformedEncoding("耐久千分比超出 0..=1000"));
    }
    if let (Some(min_d), Some(max_d)) = (rule.min_durability_permille, rule.max_durability_permille)
    {
        if min_d > max_d {
            return Err(EnchantError::MalformedEncoding("耐久范围上下界倒置"));
        }
    }
    Ok(())
}

/// 校验整份分拣策略的规则数量及各条规则合法性。
pub fn validate_filter_policy(policy: &LootFilterPolicy) -> Result<(), EnchantError> {
    if policy.rules.len() > MAX_FILTER_RULES {
        return Err(EnchantError::MalformedEncoding("分拣规则数量超限"));
    }
    for rule in &policy.rules {
        validate_filter_rule(rule)?;
    }
    Ok(())
}

/// 把 [`LootFilterPolicy`] 编码为确定性 `LFP1` 二进制字节。
pub fn encode_filter_policy(policy: &LootFilterPolicy) -> Result<Vec<u8>, EnchantError> {
    validate_filter_policy(policy)?;
    let total_len = FILTER_HEADER_LEN + policy.rules.len() * FILTER_RULE_LEN;
    if total_len > MAX_POLICY_BYTES {
        return Err(EnchantError::MalformedEncoding("分拣策略编码超限"));
    }
    let mut out = Vec::with_capacity(total_len);
    out.extend_from_slice(&LOOT_FILTER_MAGIC);
    out.push(LOOT_FILTER_CODEC_VERSION);
    out.push(u8::from(policy.protect_locked));
    out.push(encode_action(policy.default_action));
    out.push(policy.rules.len() as u8);
    for rule in &policy.rules {
        let mut mask = 0u8;
        if rule.category.is_some() {
            mask |= 1 << 0;
        }
        if rule.min_rarity.is_some() {
            mask |= 1 << 1;
        }
        if rule.max_rarity.is_some() {
            mask |= 1 << 2;
        }
        if rule.min_enchants.is_some() {
            mask |= 1 << 3;
        }
        if rule.max_enchants.is_some() {
            mask |= 1 << 4;
        }
        if rule.min_durability_permille.is_some() {
            mask |= 1 << 5;
        }
        if rule.max_durability_permille.is_some() {
            mask |= 1 << 6;
        }
        out.push(mask);
        out.push(encode_action(rule.action));
        out.push(rule.category.map_or(0, encode_category));
        out.push(rule.min_rarity.map_or(0, |r| r as u8));
        out.push(rule.max_rarity.map_or(0, |r| r as u8));
        out.push(rule.min_enchants.unwrap_or(0));
        out.push(rule.max_enchants.unwrap_or(0));
        out.extend_from_slice(&rule.min_durability_permille.unwrap_or(0).to_le_bytes());
        out.extend_from_slice(&rule.max_durability_permille.unwrap_or(0).to_le_bytes());
    }
    Ok(out)
}

/// 从 `LFP1` 二进制字节解码并校验 [`LootFilterPolicy`]。
pub fn decode_filter_policy(bytes: &[u8]) -> Result<LootFilterPolicy, EnchantError> {
    if bytes.len() < FILTER_HEADER_LEN || bytes.len() > MAX_POLICY_BYTES {
        return Err(EnchantError::MalformedEncoding("分拣策略长度越界"));
    }
    if bytes[0..4] != LOOT_FILTER_MAGIC {
        return Err(EnchantError::MalformedEncoding("分拣策略魔数不匹配"));
    }
    if bytes[4] != LOOT_FILTER_CODEC_VERSION {
        return Err(EnchantError::MalformedEncoding("分拣策略版本不支持"));
    }
    let flags = bytes[5];
    if flags & !0x01 != 0 {
        return Err(EnchantError::MalformedEncoding("分拣策略保留标志位非零"));
    }
    let default_action = decode_action(bytes[6])?;
    let count = bytes[7] as usize;
    if count > MAX_FILTER_RULES {
        return Err(EnchantError::MalformedEncoding("分拣规则数量超限"));
    }
    if bytes.len() != FILTER_HEADER_LEN + count * FILTER_RULE_LEN {
        return Err(EnchantError::MalformedEncoding("分拣策略字节长度不符"));
    }
    let mut rules = Vec::with_capacity(count);
    let mut pos = FILTER_HEADER_LEN;
    for _ in 0..count {
        let mask = bytes[pos];
        if mask & 0x80 != 0 {
            return Err(EnchantError::MalformedEncoding("分拣规则保留掩码位非零"));
        }
        let action = decode_action(bytes[pos + 1])?;
        let raw_min_d = u16::from_le_bytes([bytes[pos + 7], bytes[pos + 8]]);
        let raw_max_d = u16::from_le_bytes([bytes[pos + 9], bytes[pos + 10]]);
        let rule = FilterRule {
            category: opt_field(mask & (1 << 0) != 0, bytes[pos + 2], decode_category)?,
            min_rarity: opt_field(mask & (1 << 1) != 0, bytes[pos + 3], decode_rarity)?,
            max_rarity: opt_field(mask & (1 << 2) != 0, bytes[pos + 4], decode_rarity)?,
            min_enchants: opt_u8(mask & (1 << 3) != 0, bytes[pos + 5])?,
            max_enchants: opt_u8(mask & (1 << 4) != 0, bytes[pos + 6])?,
            min_durability_permille: opt_u16(mask & (1 << 5) != 0, raw_min_d)?,
            max_durability_permille: opt_u16(mask & (1 << 6) != 0, raw_max_d)?,
            action,
        };
        pos += FILTER_RULE_LEN;
        validate_filter_rule(&rule)?;
        rules.push(rule);
    }
    Ok(LootFilterPolicy {
        protect_locked: flags & 0x01 != 0,
        rules,
        default_action,
    })
}

fn opt_field<T>(
    present: bool,
    raw: u8,
    decode: fn(u8) -> Result<T, EnchantError>,
) -> Result<Option<T>, EnchantError> {
    if present {
        Ok(Some(decode(raw)?))
    } else if raw == 0 {
        Ok(None)
    } else {
        Err(EnchantError::MalformedEncoding("未启用字段包含非零字节"))
    }
}

fn opt_u8(present: bool, raw: u8) -> Result<Option<u8>, EnchantError> {
    if present {
        Ok(Some(raw))
    } else if raw == 0 {
        Ok(None)
    } else {
        Err(EnchantError::MalformedEncoding("未启用字段包含非零字节"))
    }
}

fn opt_u16(present: bool, raw: u16) -> Result<Option<u16>, EnchantError> {
    if present {
        Ok(Some(raw))
    } else if raw == 0 {
        Ok(None)
    } else {
        Err(EnchantError::MalformedEncoding("未启用字段包含非零字节"))
    }
}

const fn encode_category(cat: LootCategory) -> u8 {
    match cat {
        LootCategory::Tool => 0,
        LootCategory::Weapon => 1,
        LootCategory::Armor => 2,
        LootCategory::Scroll => 3,
        LootCategory::Material => 4,
        LootCategory::Junk => 5,
    }
}

fn decode_category(raw: u8) -> Result<LootCategory, EnchantError> {
    match raw {
        0 => Ok(LootCategory::Tool),
        1 => Ok(LootCategory::Weapon),
        2 => Ok(LootCategory::Armor),
        3 => Ok(LootCategory::Scroll),
        4 => Ok(LootCategory::Material),
        5 => Ok(LootCategory::Junk),
        _ => Err(EnchantError::MalformedEncoding("未知物品类别编码")),
    }
}

fn decode_rarity(raw: u8) -> Result<Rarity, EnchantError> {
    match raw {
        0 => Ok(Rarity::Common),
        1 => Ok(Rarity::Uncommon),
        2 => Ok(Rarity::Rare),
        3 => Ok(Rarity::Epic),
        4 => Ok(Rarity::Relic),
        _ => Err(EnchantError::MalformedEncoding("未知稀有度编码")),
    }
}

const fn encode_action(action: SortAction) -> u8 {
    match action {
        SortAction::Keep => 0,
        SortAction::Destroy => 1,
        SortAction::Salvage => 2,
    }
}

fn decode_action(raw: u8) -> Result<SortAction, EnchantError> {
    match raw {
        0 => Ok(SortAction::Keep),
        1 => Ok(SortAction::Destroy),
        2 => Ok(SortAction::Salvage),
        _ => Err(EnchantError::MalformedEncoding("未知分拣动作编码")),
    }
}
