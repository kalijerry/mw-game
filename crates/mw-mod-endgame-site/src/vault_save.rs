//! 储能塔的存档：按核心位置记存量（毫单位），读档后放进待接手表，结构成形时接回。
//! 层数不存，由结构现场数出来。

use crate::vault::VaultSite;
use mw_machine::Factory;
use mw_runtime::{Reader, Writer};
use mw_world::BlockPos;
use std::collections::BTreeMap;

const VERSION: u8 = 1;

impl VaultSite {
    /// 全部塔的存档字节，含还没接回与停止中的待接手存量。
    pub fn save(&self, factory: &Factory) -> Vec<u8> {
        let mut all: BTreeMap<BlockPos, u64> = self.pending.clone();
        for (&core, &at) in &self.rows {
            if let Some(i) = factory.power.site_store(at) {
                all.insert(core, factory.plant.grid().stored(i));
            }
        }
        let mut w = Writer::new();
        w.u8(VERSION).u32(all.len() as u32);
        for (pos, mu) in all {
            w.pos(pos).u64(mu);
        }
        w.finish()
    }

    /// 读回 [`Self::save`] 的字节。坏存档整体拒绝，站点保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let cut = |_| "储能塔存档被截断".to_string();
        let mut r = Reader::new(bytes);
        if r.u8().map_err(|_| "储能塔存档为空")? != VERSION {
            return Err("未知的储能塔存档版本".into());
        }
        let count = r.u32().map_err(cut)?;
        let mut pending = BTreeMap::new();
        for _ in 0..count {
            let pos = r.pos().map_err(cut)?;
            let mu = r.u64().map_err(cut)?;
            if pending.insert(pos, mu).is_some() {
                return Err("储能塔存档里核心位置重复".into());
            }
        }
        if !r.is_empty() {
            return Err("储能塔存档尾部多余".into());
        }
        self.pending = pending;
        Ok(())
    }
}
