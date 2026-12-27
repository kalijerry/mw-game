//! 存档：版本、游戏秒，然后是管廊件和用能账。

use crate::{Account, UtilitySite, CATALOG};
use mw_world::{put_pos, take_pos};

const VERSION: u8 = 1;
const SHORT: &str = "管廊状态长度不对";

fn take_name<'a>(rest: &mut &'a [u8]) -> Result<&'a [u8], String> {
    let (&len, tail) = rest.split_first().ok_or(SHORT)?;
    let (name, tail) = tail.split_at_checked(len.into()).ok_or(SHORT)?;
    *rest = tail;
    Ok(name)
}

fn take_u64(rest: &mut &[u8]) -> Result<u64, String> {
    let (n, tail) = rest.split_first_chunk().ok_or(SHORT)?;
    *rest = tail;
    Ok(u64::from_le_bytes(*n))
}

fn put_name(out: &mut Vec<u8>, name: &str) {
    out.push(name.len() as u8);
    out.extend(name.as_bytes());
}

impl UtilitySite {
    /// 存档字节。罐里的流体归机器存档。
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        out.extend(self.slice.to_le_bytes());
        out.extend((self.pieces.len() as u64).to_le_bytes());
        for (&pos, &part) in &self.pieces {
            put_pos(&mut out, pos);
            put_name(&mut out, CATALOG[part].0);
            out.push(self.priority(pos));
        }
        for (fluid, a) in &self.ledger.accounts {
            put_name(&mut out, fluid);
            for n in [a.delivered, a.lost, a.vented] {
                out.extend(n.to_le_bytes());
            }
        }
        out
    }

    /// 读回存档；清单里已经没有的件跳过。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let (&version, mut rest) = bytes.split_first().ok_or("管廊状态为空")?;
        if version != VERSION {
            return Err("管廊状态版本不对".into());
        }
        let slice = take_u64(&mut rest)?;
        let count = take_u64(&mut rest)?;
        let (mut pieces, mut priority) = (Vec::new(), Vec::new());
        for _ in 0..count {
            let pos = take_pos(&mut rest)?;
            let name = take_name(&mut rest)?;
            let (&level, tail) = rest.split_first().ok_or(SHORT)?;
            rest = tail;
            if let Some(part) = CATALOG.iter().position(|(n, _)| n.as_bytes() == name) {
                pieces.push((pos, part));
                if level != 1 {
                    priority.push((pos, level % 3));
                }
            }
        }
        let mut accounts = Vec::new();
        while !rest.is_empty() {
            let fluid = String::from_utf8_lossy(take_name(&mut rest)?).into_owned();
            let account = Account {
                delivered: take_u64(&mut rest)?,
                lost: take_u64(&mut rest)?,
                vented: take_u64(&mut rest)?,
            };
            accounts.push((fluid, account));
        }
        self.slice = slice;
        self.pieces = pieces.into_iter().collect();
        self.priority = priority.into_iter().collect();
        self.ledger.accounts = accounts.into_iter().collect();
        Ok(())
    }
}
