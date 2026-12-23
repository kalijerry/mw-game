//! 阵列的存档：按控制器位置记存量（毫单位）和充电来源，读档后放进待接手表，结构成形时接回。

use crate::site::StorageSite;
use mw_machine::Factory;
use mw_runtime::{Reader, Writer};
use mw_world::BlockPos;

const VERSION: u8 = 2;

impl StorageSite {
    /// 全部阵列的存档字节，含还没接回的待接手存量。
    pub fn save(&self, factory: &Factory) -> Vec<u8> {
        let mut all: std::collections::BTreeMap<BlockPos, u64> = self.pending.clone();
        for (&ctl, &at) in &self.rows {
            if let Some(i) = factory.power.site_store(at) {
                all.insert(ctl, factory.plant.grid().stored(i));
            }
        }
        let mut w = Writer::new();
        w.u8(VERSION).u32(all.len() as u32);
        for (pos, mu) in all {
            let any = self.charge_any.contains(&pos);
            w.pos(pos).u64(mu).u8(u8::from(any));
        }
        w.finish()
    }

    /// 读回 [`Self::save`] 的字节。坏存档整体拒绝，站点保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let cut = |_| "储能存档被截断".to_string();
        let mut r = Reader::new(bytes);
        if r.u8().map_err(|_| "储能存档为空")? != VERSION {
            return Err("未知的储能存档版本".into());
        }
        let count = r.u32().map_err(cut)?;
        let mut pending = std::collections::BTreeMap::new();
        let mut charge_any = std::collections::BTreeSet::new();
        for _ in 0..count {
            let pos = r.pos().map_err(cut)?;
            let mu = r.u64().map_err(cut)?;
            match r.u8().map_err(cut)? {
                0 => {}
                1 => {
                    charge_any.insert(pos);
                }
                _ => return Err("储能存档里充电来源不对".into()),
            }
            if pending.insert(pos, mu).is_some() {
                return Err("储能存档里控制器位置重复".into());
            }
        }
        if !r.is_empty() {
            return Err("储能存档尾部多余".into());
        }
        self.pending = pending;
        self.charge_any = charge_any;
        Ok(())
    }
}
