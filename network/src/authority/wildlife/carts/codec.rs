//! 功能矿车扩展状态的规范二进制编解码（魔数 `MWC1` v1）。

use super::CartRecord;
use mw_items::{ItemRegistry, ItemStack};
use mw_mod_containers::Chest;
use std::collections::BTreeMap;
use std::sync::Arc;

const MAGIC: &[u8; 4] = b"MWC1";
const VERSION: u32 = 1;
const MAX_CARTS: usize = 65_536;
const MAX_SLOTS: usize = 64;

/// 编码为确定性小端字节（按实体编号升序）。
pub(super) fn encode(records: &BTreeMap<u64, CartRecord>) -> Result<Vec<u8>, String> {
    if records.len() > MAX_CARTS {
        return Err("功能矿车数量超过编解码上限".into());
    }
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&(records.len() as u32).to_le_bytes());
    for (&id, rec) in records {
        out.extend_from_slice(&id.to_le_bytes());
        out.push(u8::from(rec.locked));
        out.extend_from_slice(&rec.fuel_ms.to_le_bytes());
        match rec.fuse_ms {
            Some(ms) => {
                out.push(1);
                out.extend_from_slice(&ms.to_le_bytes());
            }
            None => out.push(0),
        }
        match &rec.container {
            Some(chest) => {
                let slots = chest.slots();
                if slots.len() > MAX_SLOTS {
                    return Err("矿车容器格数超限".into());
                }
                out.push(slots.len() as u8);
                for slot in slots {
                    match slot {
                        Some(stack) => {
                            let key = chest.items().get(stack.item).key.as_bytes();
                            let len = u16::try_from(key.len()).map_err(|_| "物品键过长")?;
                            out.push(1);
                            out.extend_from_slice(&len.to_le_bytes());
                            out.extend_from_slice(key);
                            out.extend_from_slice(&stack.count.to_le_bytes());
                        }
                        None => out.push(0),
                    }
                }
            }
            None => out.push(0),
        }
    }
    Ok(out)
}

fn take<'a>(buf: &mut &'a [u8], n: usize) -> Result<&'a [u8], String> {
    let (h, t) = buf.split_at_checked(n).ok_or("数据被截断")?;
    *buf = t;
    Ok(h)
}

/// 解码并校验魔数、版本、格数与尾字节。
pub(super) fn decode(
    bytes: &[u8],
    items: &Arc<ItemRegistry>,
) -> Result<BTreeMap<u64, CartRecord>, String> {
    let mut cur = bytes;
    if take(&mut cur, 4)? != MAGIC {
        return Err("魔数不符".into());
    }
    let ver = u32::from_le_bytes(take(&mut cur, 4)?.try_into().unwrap());
    if ver != VERSION {
        return Err(format!("不支持的版本号 {ver}"));
    }
    let count = u32::from_le_bytes(take(&mut cur, 4)?.try_into().unwrap()) as usize;
    if count > MAX_CARTS {
        return Err("功能矿车数量超限".into());
    }
    let mut out = BTreeMap::new();
    for _ in 0..count {
        let id = u64::from_le_bytes(take(&mut cur, 8)?.try_into().unwrap());
        if out.contains_key(&id) {
            return Err(format!("重复的矿车编号 {id}"));
        }
        let locked = match take(&mut cur, 1)?[0] {
            0 => false,
            1 => true,
            other => return Err(format!("非法锁定标记 {other}")),
        };
        let fuel_ms = u64::from_le_bytes(take(&mut cur, 8)?.try_into().unwrap());
        let fuse_ms = match take(&mut cur, 1)?[0] {
            0 => None,
            1 => Some(u64::from_le_bytes(take(&mut cur, 8)?.try_into().unwrap())),
            other => return Err(format!("非法引信标记 {other}")),
        };
        let slot_count = usize::from(take(&mut cur, 1)?[0]);
        if slot_count > MAX_SLOTS {
            return Err("矿车容器格数超限".into());
        }
        let container = if slot_count == 0 {
            None
        } else {
            let mut chest = Chest::new(slot_count, items.clone());
            for i in 0..slot_count {
                match take(&mut cur, 1)?[0] {
                    0 => {}
                    1 => {
                        let klen =
                            usize::from(u16::from_le_bytes(take(&mut cur, 2)?.try_into().unwrap()));
                        let key = std::str::from_utf8(take(&mut cur, klen)?)
                            .map_err(|_| "物品键不是有效 UTF-8")?;
                        let cnt = u32::from_le_bytes(take(&mut cur, 4)?.try_into().unwrap());
                        let Some(item_id) = items.id(key) else {
                            return Err(format!("未知物品键：{key}"));
                        };
                        let max_stack = items.max_stack(item_id);
                        if cnt == 0 || cnt > max_stack {
                            return Err(format!(
                                "物品 {key} 数量 {cnt} 超出有效范围 1..={max_stack}"
                            ));
                        }
                        let _ = chest.set_slot(i, Some(ItemStack::new(item_id, cnt)));
                    }
                    other => return Err(format!("非法槽位标记 {other}")),
                }
            }
            Some(chest)
        };
        out.insert(
            id,
            CartRecord {
                container,
                locked,
                fuel_ms,
                fuse_ms,
            },
        );
    }
    if !cur.is_empty() {
        return Err("存在多余尾字节".into());
    }
    Ok(out)
}
