//! 订单列表的存档：每张订单的终端、产物和引擎、送料记录。

use super::{Order, Orders};
use crate::ItemNames;
use mw_items::{ItemId, ItemRegistry};
use mw_vault::card::CardBook;
use mw_vault::codec::Names;
use mw_vault::dispatch::Dispatch;
use mw_vault::engine::Engine;
use mw_vault::media::Medium;
use mw_world::{put_pos, take_pos};

const VERSION: u8 = 2;
const VERSION_WITH_RECLAIM: u8 = 3;

fn put(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend((bytes.len() as u32).to_le_bytes());
    out.extend(bytes);
}

fn take<'a>(rest: &mut &'a [u8], n: usize) -> Result<&'a [u8], String> {
    if rest.len() < n {
        return Err("订单存档被截断".into());
    }
    let (head, tail) = rest.split_at(n);
    *rest = tail;
    Ok(head)
}

fn number<const N: usize>(rest: &mut &[u8]) -> Result<[u8; N], String> {
    let mut b = [0; N];
    b.copy_from_slice(take(rest, N)?);
    Ok(b)
}

fn blob<'a>(rest: &mut &'a [u8]) -> Result<&'a [u8], String> {
    let n = u32::from_le_bytes(number(rest)?) as usize;
    take(rest, n)
}

impl Orders {
    pub(crate) fn save(&self, items: &ItemRegistry) -> Result<Vec<u8>, String> {
        let names = ItemNames(items);
        let version = if self.reclaim.is_empty() {
            VERSION
        } else {
            VERSION_WITH_RECLAIM
        };
        let mut out = vec![version];
        out.extend(self.next_id.to_le_bytes());
        out.extend((self.list.len() as u32).to_le_bytes());
        for o in &self.list {
            out.extend(o.id.to_le_bytes());
            put_pos(&mut out, o.term);
            let item = ((o.key as usize) < items.len())
                .then(|| items.get(ItemId(o.key)).key.clone())
                .ok_or("订单的物品不在物品表里")?;
            put(&mut out, item.as_bytes());
            out.extend(o.qty.to_le_bytes());
            out.extend(o.total.to_le_bytes());
            out.extend(o.dropped.to_le_bytes());
            put(&mut out, &o.engine.save(&names)?);
            put(&mut out, &o.dispatch.save());
        }
        if !self.reclaim.is_empty() {
            out.extend((self.reclaim.len() as u32).to_le_bytes());
            for (&machine, &term) in &self.reclaim {
                out.extend(machine.to_le_bytes());
                put_pos(&mut out, term);
            }
        }
        Ok(out)
    }

    pub(crate) fn load(bytes: &[u8], items: &ItemRegistry) -> Result<Self, String> {
        let names = ItemNames(items);
        let mut rest = bytes;
        let version = take(&mut rest, 1)?[0];
        if version != VERSION && version != VERSION_WITH_RECLAIM {
            return Err("订单存档版本不认识".into());
        }
        let mut out = Self {
            next_id: u64::from_le_bytes(number(&mut rest)?),
            finished: Vec::new(),
            list: Vec::new(),
            reclaim: std::collections::BTreeMap::new(),
        };
        for _ in 0..u32::from_le_bytes(number(&mut rest)?) {
            let id = u64::from_le_bytes(number(&mut rest)?);
            let term = take_pos(&mut rest).map_err(|e| e.to_string())?;
            let name = std::str::from_utf8(blob(&mut rest)?).map_err(|e| e.to_string())?;
            let key = names
                .key(Medium::Item, name)
                .ok_or("订单的物品当前不存在")?;
            let qty = u64::from_le_bytes(number(&mut rest)?);
            let total = u64::from_le_bytes(number(&mut rest)?);
            let dropped = u64::from_le_bytes(number(&mut rest)?);
            let mut engine = Engine::load(CardBook::new(), blob(&mut rest)?, &names)?;
            engine.wait_for_machines();
            out.list.push(Order {
                id,
                term,
                key,
                qty,
                total,
                dropped,
                engine,
                dispatch: Dispatch::load(blob(&mut rest)?)?,
            });
        }
        if version == VERSION_WITH_RECLAIM {
            for _ in 0..u32::from_le_bytes(number(&mut rest)?) {
                let machine = u32::from_le_bytes(number(&mut rest)?);
                let term = take_pos(&mut rest).map_err(|e| e.to_string())?;
                out.reclaim.insert(machine, term);
            }
        }
        if !rest.is_empty() {
            return Err("订单存档末尾有多余数据".into());
        }
        Ok(out)
    }
}
