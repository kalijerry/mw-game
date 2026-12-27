//! 催化熔炉的存档：按控制器位置记单元字节、已结算批数与没搬出的合金。读档后等结构成形接手。

use crate::catalyst::{CatalystSite, Kept};
use mw_runtime::{Reader, Writer};
use std::collections::BTreeMap;

const VERSION: u8 = 3;

impl CatalystSite {
    /// 全部熔炉的存档字节，含暂时没成形的。
    pub fn save(&self) -> Vec<u8> {
        let mut all = self.pending.clone();
        let rows = self.forges.rows.read().unwrap_or_else(|e| e.into_inner());
        for (&pos, row) in rows.iter() {
            let kept = Kept {
                unit: row.unit.snapshot(),
                settled: row.settled,
                owed: row.owed,
                smelt: row.smelt,
            };
            all.insert(pos, kept);
        }
        let mut w = Writer::new();
        w.u8(VERSION).u32(all.len() as u32);
        for (pos, kept) in all {
            w.pos(pos).u32(kept.settled).u32(kept.owed);
            w.u8(kept.smelt).bytes(&kept.unit);
        }
        w.finish()
    }

    /// 读回 [`Self::save`] 的字节。坏存档整体拒绝，站点保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let cut = |_| "催化熔炉存档被截断".to_string();
        let mut r = Reader::new(bytes);
        if r.u8().map_err(|_| "催化熔炉存档为空")? != VERSION {
            return Err("未知的催化熔炉存档版本".into());
        }
        let count = r.u32().map_err(cut)?;
        let mut pending = BTreeMap::new();
        for _ in 0..count {
            let pos = r.pos().map_err(cut)?;
            let settled = r.u32().map_err(cut)?;
            let owed = r.u32().map_err(cut)?;
            let smelt = r.u8().map_err(cut)?;
            let unit = r.bytes().map_err(cut)?.to_vec();
            let kept = Kept {
                unit,
                settled,
                owed,
                smelt,
            };
            if pending.insert(pos, kept).is_some() {
                return Err("催化熔炉存档里位置重复".into());
            }
        }
        if !r.is_empty() {
            return Err("催化熔炉存档尾部多余".into());
        }
        // 已经在运转的炉直接换成存档状态，其余等结构成形。
        let mut rows = self.forges.rows.write().unwrap_or_else(|e| e.into_inner());
        for (pos, row) in rows.iter_mut() {
            if let Some(kept) = pending.remove(pos) {
                if let Err(e) = row.unit.restore(&kept.unit) {
                    eprintln!("存档里 {pos:?} 的催化熔炉读不出：{e}");
                }
                (row.settled, row.owed, row.smelt) = (kept.settled, kept.owed, kept.smelt);
                row.refresh_regen();
            }
        }
        drop(rows);
        self.pending = pending;
        Ok(())
    }
}
