//! 存档：版本、条数，每个头槽的坐标和接了几级。

use super::{ExtractionSite, MAX_LINE};
use mw_world::{put_pos, take_pos};
use std::collections::BTreeMap;

const VERSION: u8 = 1;

impl ExtractionSite {
    /// 存档字节。
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        out.extend((self.lines.len() as u32).to_le_bytes());
        for (&pos, &n) in &self.lines {
            put_pos(&mut out, pos);
            out.extend(n.to_le_bytes());
        }
        out
    }

    /// 读回存档；坏数据整份拒绝。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        const BAD: &str = "萃取线状态长度不对";
        let (&version, rest) = bytes.split_first().ok_or("萃取线状态为空")?;
        if version != VERSION {
            return Err("萃取线状态版本不对".into());
        }
        let (count, mut body) = rest.split_first_chunk::<4>().ok_or(BAD)?;
        let mut lines = BTreeMap::new();
        for _ in 0..u32::from_le_bytes(*count) {
            let pos = take_pos(&mut body)?;
            let (&n, rest) = body.split_first_chunk::<2>().ok_or(BAD)?;
            body = rest;
            let n = u16::from_le_bytes(n);
            if n > MAX_LINE {
                return Err("萃取线的级数不对".into());
            }
            lines.insert(pos, n);
        }
        if !body.is_empty() {
            return Err(BAD.into());
        }
        self.lines = lines;
        Ok(())
    }
}
