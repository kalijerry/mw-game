//! 收集器的存档：按方块位置记单元字节。读档后放进待认领表，方块出现时接手。

use crate::site::EndgameSite;
use mw_machine::Factory;
use mw_runtime::{Reader, Writer};
use mw_world::BlockPos;
use std::collections::BTreeMap;

const VERSION: u8 = 1;

impl EndgameSite {
    /// 全部收集器的存档字节，含还没被方块认领的待接手状态。单元先推进到存档时刻。
    pub fn save(&self, factory: &Factory) -> Vec<u8> {
        let now = factory.plant.now_ms();
        let mut all: BTreeMap<BlockPos, Vec<u8>> = self.pending.clone();
        let rows = self.units.rows.read().unwrap_or_else(|e| e.into_inner());
        for (&pos, row) in rows.iter() {
            all.insert(pos, row.unit.snapshot_at(now));
        }
        let mut w = Writer::new();
        w.u8(VERSION).u32(all.len() as u32);
        for (pos, bytes) in all {
            w.pos(pos).bytes(&bytes);
        }
        w.finish()
    }

    /// 读回 [`Self::save`] 的字节。坏存档整体拒绝，站点保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let cut = |_| "终局设备存档被截断".to_string();
        let mut r = Reader::new(bytes);
        if r.u8().map_err(|_| "终局设备存档为空")? != VERSION {
            return Err("未知的终局设备存档版本".into());
        }
        let count = r.u32().map_err(cut)?;
        let mut pending = BTreeMap::new();
        for _ in 0..count {
            let pos = r.pos().map_err(cut)?;
            let body = r.bytes().map_err(cut)?.to_vec();
            if pending.insert(pos, body).is_some() {
                return Err("终局设备存档里位置重复".into());
            }
        }
        if !r.is_empty() {
            return Err("终局设备存档尾部多余".into());
        }
        // 已经在运转的单元直接换成存档状态；其余等方块来认领。
        let mut rows = self.units.rows.write().unwrap_or_else(|e| e.into_inner());
        for (pos, row) in rows.iter_mut() {
            if let Some(b) = pending.remove(pos) {
                if let Err(e) = row.unit.restore(&b) {
                    eprintln!("存档里 {pos:?} 的微粒收集器读不出：{e}");
                }
            }
        }
        drop(rows);
        self.pending = pending;
        Ok(())
    }
}
