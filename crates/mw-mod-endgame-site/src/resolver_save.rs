//! 解析炉的存档：按控制器位置记单元字节与没搬出的产物。读档后等结构成形接手。

use crate::resolver::{Kept, ResolverSite};
use mw_runtime::{Reader, Writer};
use std::collections::BTreeMap;

const VERSION: u8 = 1;

impl ResolverSite {
    /// 全部解析炉的存档字节，含暂时没成形的。
    pub fn save(&self) -> Vec<u8> {
        let mut all = self.pending.clone();
        let rows = self.furnaces.rows.read().unwrap_or_else(|e| e.into_inner());
        for (&pos, row) in rows.iter() {
            all.insert(
                pos,
                Kept {
                    unit: row.unit.snapshot(),
                    owed: row.owed.clone(),
                },
            );
        }
        let mut w = Writer::new();
        w.u8(VERSION).u32(all.len() as u32);
        for (pos, kept) in all {
            w.pos(pos).bytes(&kept.unit).u32(kept.owed.len() as u32);
            for (item, n) in kept.owed {
                w.u32(item).u64(n);
            }
        }
        w.finish()
    }

    /// 读回 [`Self::save`] 的字节。坏存档整体拒绝，站点保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let cut = |_| "解析炉存档被截断".to_string();
        let mut r = Reader::new(bytes);
        if r.u8().map_err(|_| "解析炉存档为空")? != VERSION {
            return Err("未知的解析炉存档版本".into());
        }
        let count = r.u32().map_err(cut)?;
        let mut pending = BTreeMap::new();
        for _ in 0..count {
            let pos = r.pos().map_err(cut)?;
            let unit = r.bytes().map_err(cut)?.to_vec();
            let mut owed = BTreeMap::new();
            for _ in 0..r.u32().map_err(cut)? {
                let item = r.u32().map_err(cut)?;
                let n = r.u64().map_err(cut)?;
                owed.insert(item, n);
            }
            if pending.insert(pos, Kept { unit, owed }).is_some() {
                return Err("解析炉存档里位置重复".into());
            }
        }
        if !r.is_empty() {
            return Err("解析炉存档尾部多余".into());
        }
        // 已经在运转的炉直接换成存档状态，其余等结构成形。
        let mut rows = self
            .furnaces
            .rows
            .write()
            .unwrap_or_else(|e| e.into_inner());
        for (pos, row) in rows.iter_mut() {
            if let Some(kept) = pending.remove(pos) {
                if let Err(e) = row.unit.restore(&kept.unit) {
                    eprintln!("存档里 {pos:?} 的解析炉读不出：{e}");
                }
                row.owed = kept.owed;
            }
        }
        drop(rows);
        self.pending = pending;
        Ok(())
    }
}
