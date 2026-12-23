//! 存档：按控制器位置记水库账与两侧缓冲（缓冲里的电并进进出账，读回后重新建端子）。

use super::row::Row;
use super::site::PumpedSite;
use mw_gridstore::Station;
use mw_machine::Factory;
use mw_runtime::{Reader, Writer};
use std::collections::BTreeMap;

const VERSION: u8 = 1;

impl PumpedSite {
    /// 全部站的存档字节。
    pub fn save(&self, factory: &Factory) -> Vec<u8> {
        let rows = self.rows.0.read().unwrap_or_else(|e| e.into_inner());
        let grid = factory.plant.grid();
        let mut w = Writer::new();
        w.u8(VERSION).u32(rows.len() as u32);
        for (pos, row) in rows.iter() {
            w.pos(*pos);
            let inbox: u64 = row.pumps.iter().map(|o| grid.stored(o.index)).sum();
            let outbox: u64 = row.turbines.iter().map(|o| grid.fuel(o.index)).sum();
            for v in [
                row.water,
                u64::from(row.head),
                row.inbox + inbox,
                row.outbox + outbox,
            ] {
                w.u64(v);
            }
            w.bytes(&row.station.encode());
        }
        w.finish()
    }

    /// 读回 [`Self::save`] 的字节。坏存档整体拒绝，站点保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let cut = |_| "抽水蓄能存档被截断".to_string();
        let mut r = Reader::new(bytes);
        if r.u8().map_err(|_| "抽水蓄能存档为空")? != VERSION {
            return Err("未知的抽水蓄能存档版本".into());
        }
        let mut loaded = BTreeMap::new();
        for _ in 0..r.u32().map_err(cut)? {
            let pos = r.pos().map_err(cut)?;
            let water = r.u64().map_err(cut)?;
            let head = u32::try_from(r.u64().map_err(cut)?).map_err(|_| "抽水蓄能水头越界")?;
            let mut row = Row::new(water, head);
            row.inbox = r.u64().map_err(cut)?;
            row.outbox = r.u64().map_err(cut)?;
            let station = r.bytes().map_err(cut)?;
            row.station =
                Station::decode(station).map_err(|_| "抽水蓄能水库账读不出".to_string())?;
            if loaded.insert(pos, row).is_some() {
                return Err("抽水蓄能存档里控制器位置重复".into());
            }
        }
        if !r.is_empty() {
            return Err("抽水蓄能存档尾部多余".into());
        }
        *self.rows.0.write().unwrap_or_else(|e| e.into_inner()) = loaded;
        Ok(())
    }
}
