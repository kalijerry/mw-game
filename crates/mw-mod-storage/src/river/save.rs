//! 存档：已结算到的秒和每座库的水量。缓冲里不足一秒的电不存。

use super::client::Row;
use super::site::{empty_dam, RiverSite};
use mw_runtime::{Reader, Writer};
use std::collections::BTreeMap;

const VERSION: u8 = 1;

impl RiverSite {
    /// 全部站的存档字节。
    pub fn save(&self) -> Vec<u8> {
        let book = self.rows.0.read().unwrap_or_else(|e| e.into_inner());
        let mut w = Writer::new();
        w.u8(VERSION).u64(book.second).u32(book.rows.len() as u32);
        for (pos, row) in &book.rows {
            w.pos(*pos);
            w.u64(row.dam.water);
            w.u64(row.dam.capacity);
        }
        w.finish()
    }

    /// 读回 [`Self::save`] 的字节。坏存档整体拒绝。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let cut = |_| "河坝水电存档被截断".to_string();
        let mut r = Reader::new(bytes);
        if r.u8().map_err(cut)? != VERSION {
            return Err("未知的河坝水电存档版本".into());
        }
        let second = r.u64().map_err(cut)?;
        let mut rows = BTreeMap::new();
        for _ in 0..r.u32().map_err(cut)? {
            let pos = r.pos().map_err(cut)?;
            let mut dam = empty_dam();
            dam.water = r.u64().map_err(cut)?;
            dam.capacity = r.u64().map_err(cut)?;
            let row = Row {
                dam,
                mean: 0,
                turbines: Vec::new(),
            };
            if rows.insert(pos, row).is_some() {
                return Err("河坝水电存档里位置重复".into());
            }
        }
        if !r.is_empty() {
            return Err("河坝水电存档尾部多余".into());
        }
        let mut book = self.rows.0.write().unwrap_or_else(|e| e.into_inner());
        (book.rows, book.second) = (rows, second);
        Ok(())
    }
}
