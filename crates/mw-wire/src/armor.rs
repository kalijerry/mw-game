//! 看得见的其他玩家身上穿戴的盔甲。以可选尾随扩展段（`0xA2`）随在场回执下发；
//! 未携带时输出零额外字节，旧固定样例逐字节保持不变。
use crate::{
    codec::{bytes, put, Input},
    WireError,
    WireError::BadRun,
    MAX_VISIBLE_PLAYERS,
};

/// 穿戴盔甲扩展段的前导标记（区别于 `0xA1` 运动元数据与 `0x00` 尾随脏字节）。
pub const ARMOR_EXT_TAG: u8 = 0xA2;
/// 护甲槽位数量，顺序固定为 头盔、胸甲、护腿、靴子。
pub const ARMOR_SLOT_COUNT: usize = 4;
/// 物品名的长度上限。
const MAX_KEY: usize = 64;

/// 完整穿戴名单：玩家号升序，及四格护甲槽的物品注册名（未穿任何护甲的人不在名单内）。
pub type ArmorList = Vec<(u64, [Option<String>; ARMOR_SLOT_COUNT])>;

pub(crate) fn write(out: &mut Vec<u8>, armor: Option<&ArmorList>) -> Result<(), WireError> {
    let Some(list) = armor else { return Ok(()) };
    if list.len() > MAX_VISIBLE_PLAYERS {
        return Err(BadRun);
    }
    out.push(ARMOR_EXT_TAG);
    put(out, list.len() as u64);
    let mut previous = 0;
    for (id, slots) in list {
        if *id <= previous {
            return Err(BadRun);
        }
        let mut mask = 0u8;
        for (i, slot) in slots.iter().enumerate() {
            if let Some(key) = slot {
                if key.is_empty() || key.len() > MAX_KEY {
                    return Err(BadRun);
                }
                mask |= 1u8 << i;
            }
        }
        if mask == 0 {
            return Err(BadRun);
        }
        previous = *id;
        put(out, *id);
        out.push(mask);
        for key in slots.iter().flatten() {
            bytes(out, key.as_bytes());
        }
    }
    Ok(())
}

/// 若下一个字节为 [`ARMOR_EXT_TAG`] 则解码完整穿戴名单；否则原样保留输入并返回 `Ok(None)`。
pub(crate) fn read_optional(input: &mut Input<'_>) -> Result<Option<ArmorList>, WireError> {
    if input.0.first().copied() != Some(ARMOR_EXT_TAG) {
        return Ok(None);
    }
    let _ = input.byte()?;
    let count = input.small()? as usize;
    if count > MAX_VISIBLE_PLAYERS {
        return Err(BadRun);
    }
    let mut list = Vec::with_capacity(count);
    let mut previous = 0;
    for _ in 0..count {
        previous = input.next_rev(previous)?;
        let mask = input.byte()?;
        if mask == 0 || (mask >> ARMOR_SLOT_COUNT) != 0 {
            return Err(BadRun);
        }
        let mut slots: [Option<String>; ARMOR_SLOT_COUNT] = Default::default();
        for (i, slot) in slots.iter_mut().enumerate() {
            if (mask & (1u8 << i)) != 0 {
                let key = std::str::from_utf8(input.bytes()?).map_err(|_| BadRun)?;
                if key.is_empty() || key.len() > MAX_KEY {
                    return Err(BadRun);
                }
                *slot = Some(key.to_owned());
            }
        }
        list.push((previous, slots));
    }
    Ok(Some(list))
}
