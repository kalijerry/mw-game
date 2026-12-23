//! 手提篮规则、编码与槽位操作：单机（`mw-play`）与联机（`mw-network`）共用。
//!
//! 篮子内容随物品堆自身的附加数据（[`BASKET_KEY`]）走，不占世界箱子表，
//! 因此放下、转移、存档和联机同步都会连同内容一起走。

use super::crops::{crop_of_seed, FIELD_CROPS};
pub use mw_crops::bio_cls_tool_later::BASKET_SLOTS;

/// 手提篮物品键名。
pub const BASKET: &str = "tool_basket";
/// 手提篮内容在物品附加数据里的键名。
pub const BASKET_KEY: &str = "farm.basket";
/// 联机意图命令里的系统名。
pub const BASKET_SYSTEM: &str = "farm_basket";

const MAGIC: &[u8; 4] = b"MWB1";
const VERSION: u8 = 1;
const MAX_BASKET_BYTES: usize = 16 * 1024;
const MAX_SLOT_FIELDS: usize = 64;

/// 剥离可选的 `base:` 命名空间前缀。
fn bare(key: &str) -> &str {
    key.strip_prefix("base:").unwrap_or(key)
}

/// 物品键是否就是手提篮本身（严禁篮子装篮子）。
pub fn is_basket_key(key: &str) -> bool {
    bare(key) == BASKET
}

/// 手提篮能否装入该物品：只收种子、作物产物、食材与饲料，拒绝篮子本身。
pub fn basket_allows(key: &str, is_food: bool) -> bool {
    let key = bare(key);
    if key.is_empty() || key == BASKET {
        return false;
    }
    if key.starts_with("seed_")
        || key.starts_with("produce_")
        || key.starts_with("flour_")
        || crop_of_seed(key).is_some()
        || FIELD_CROPS.iter().any(|c| c.produce == key)
    {
        return true;
    }
    if is_food {
        return true;
    }
    matches!(
        key,
        "berry"
            | "fiber"
            | "nut"
            | "citrus"
            | "fodder"
            | "hay_bale"
            | "raw_meat"
            | "egg"
            | "milk"
            | "sugar"
            | "salt"
            | "vinegar"
            | "tofu"
            | "coffee_ground"
            | "tea_dried"
            | "cocoa_powder"
            | "chocolate"
            | "dried_grape"
            | "spice_herb"
            | "spice_chili"
            | "ice_shard"
    )
}

/// 手提篮里的单个稳定物品槽（不含运行期编号）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BasketSlot {
    /// 稳定物品键（不含 `base:`）。
    pub item: String,
    /// 件数，至少 1。
    pub count: u32,
    /// 附加数据键值对，按键升序排列。
    pub data: Vec<(String, Vec<u8>)>,
}

impl BasketSlot {
    /// 两个槽是否装着同种物品（键和附加数据完全一致）。
    pub fn same_kind(&self, other: &Self) -> bool {
        self.item == other.item && self.data == other.data
    }

    fn validate(&self) -> Result<(), String> {
        if self.item.is_empty() || self.count == 0 {
            return Err("篮内物品无效".into());
        }
        if is_basket_key(&self.item) {
            return Err("手提篮不能装入手提篮".into());
        }
        if self.data.len() > MAX_SLOT_FIELDS {
            return Err("篮内物品附加数据项过多".into());
        }
        if self
            .data
            .iter()
            .any(|(k, _)| k.is_empty() || k == BASKET_KEY)
        {
            return Err("篮内物品附加数据键无效".into());
        }
        if self.data.windows(2).any(|w| w[0].0 >= w[1].0) {
            return Err("篮内物品附加数据键未升序或重复".into());
        }
        Ok(())
    }
}

/// 编码 12 格篮子内容。全空返回 `None`，方便从附加数据里直接删键。
pub fn encode_basket(slots: &[Option<BasketSlot>]) -> Result<Option<Vec<u8>>, String> {
    if slots.len() != BASKET_SLOTS {
        return Err("手提篮格数不对".into());
    }
    if slots.iter().all(Option::is_none) {
        return Ok(None);
    }
    let mut out = Vec::with_capacity(64);
    out.extend_from_slice(MAGIC);
    out.push(VERSION);
    out.push(BASKET_SLOTS as u8);
    for slot in slots {
        let Some(s) = slot else {
            out.push(0);
            continue;
        };
        s.validate()?;
        let item_bytes = s.item.as_bytes();
        let item_len = u16::try_from(item_bytes.len()).map_err(|_| "物品键过长")?;
        let data_len = u16::try_from(s.data.len()).map_err(|_| "附加数据项过多")?;
        out.push(1);
        out.extend_from_slice(&item_len.to_le_bytes());
        out.extend_from_slice(item_bytes);
        out.extend_from_slice(&s.count.to_le_bytes());
        out.extend_from_slice(&data_len.to_le_bytes());
        for (k, v) in &s.data {
            let kb = k.as_bytes();
            let kl = u16::try_from(kb.len()).map_err(|_| "附加数据键过长")?;
            let vl = u32::try_from(v.len()).map_err(|_| "附加数据过长")?;
            out.extend_from_slice(&kl.to_le_bytes());
            out.extend_from_slice(kb);
            out.extend_from_slice(&vl.to_le_bytes());
            out.extend_from_slice(v);
        }
        if out.len() > MAX_BASKET_BYTES {
            return Err("手提篮数据超限".into());
        }
    }
    Ok(Some(out))
}

fn take<'a>(rest: &mut &'a [u8], n: usize) -> Result<&'a [u8], String> {
    if rest.len() < n {
        return Err("手提篮数据截断".into());
    }
    let (head, tail) = rest.split_at(n);
    *rest = tail;
    Ok(head)
}

fn take_u16(rest: &mut &[u8]) -> Result<u16, String> {
    let b = take(rest, 2)?;
    Ok(u16::from_le_bytes([b[0], b[1]]))
}

fn take_u32(rest: &mut &[u8]) -> Result<u32, String> {
    let b = take(rest, 4)?;
    Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// 解码手提篮附加数据；`bytes` 为空表示空篮。拒绝损坏或嵌套手提篮。
pub fn decode_basket(bytes: Option<&[u8]>) -> Result<Vec<Option<BasketSlot>>, String> {
    let Some(bytes) = bytes else {
        return Ok(vec![None; BASKET_SLOTS]);
    };
    if bytes.is_empty() {
        return Ok(vec![None; BASKET_SLOTS]);
    }
    if bytes.len() > MAX_BASKET_BYTES {
        return Err("手提篮数据超限".into());
    }
    let mut rest = bytes;
    if take(&mut rest, 4)? != MAGIC {
        return Err("手提篮数据头无效".into());
    }
    if take(&mut rest, 1)?[0] != VERSION {
        return Err("不支持的手提篮数据版本".into());
    }
    if usize::from(take(&mut rest, 1)?[0]) != BASKET_SLOTS {
        return Err("手提篮格数不符".into());
    }
    let mut out = Vec::with_capacity(BASKET_SLOTS);
    for _ in 0..BASKET_SLOTS {
        match take(&mut rest, 1)?[0] {
            0 => out.push(None),
            1 => {
                let item_len = usize::from(take_u16(&mut rest)?);
                let item = std::str::from_utf8(take(&mut rest, item_len)?)
                    .map_err(|_| "篮内物品键不是有效文本")?
                    .to_owned();
                let count = take_u32(&mut rest)?;
                let data_len = usize::from(take_u16(&mut rest)?);
                if data_len > MAX_SLOT_FIELDS {
                    return Err("篮内物品附加数据项过多".into());
                }
                let mut data = Vec::with_capacity(data_len.min(8));
                for _ in 0..data_len {
                    let kl = usize::from(take_u16(&mut rest)?);
                    let k = std::str::from_utf8(take(&mut rest, kl)?)
                        .map_err(|_| "篮内附加数据键不是有效文本")?
                        .to_owned();
                    let vl = take_u32(&mut rest)? as usize;
                    let v = take(&mut rest, vl)?.to_vec();
                    data.push((k, v));
                }
                let slot = BasketSlot { item, count, data };
                slot.validate()?;
                out.push(Some(slot));
            }
            _ => return Err("手提篮槽位标记无效".into()),
        }
    }
    if !rest.is_empty() {
        return Err("手提篮数据有多余字节".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
