//! 设备的存档：按控制器位置记种类、推进到的游戏时间、各发电口的缓冲和设备自己的状态字节。
//! 读档时设备先放在待接手表里，控制器所在的结构成形后才接手，所以区块晚到也不丢。

use crate::kind::Kind;
use crate::site::{PowerPlantSite, Saved};
use mw_machine::Factory;
use mw_runtime::{Reader, Writer};
use mw_world::BlockPos;

const VERSION: u8 = 1;

impl PowerPlantSite {
    /// 全部设备的存档字节，含还没等到结构成形的待接手设备。
    pub fn save(&self, factory: &Factory) -> Vec<u8> {
        let rows = self.plants.rows.read().unwrap_or_else(|e| e.into_inner());
        let total = rows.len() + self.pending.len();
        let mut w = Writer::new();
        w.u8(VERSION).u32(total as u32);
        let mut put = |pos: BlockPos, kind: Kind, last_ms: u64, buffered: &[u64], bytes: &[u8]| {
            w.pos(pos).u8(kind.tag()).u64(last_ms);
            w.u8(buffered.len() as u8);
            for &b in buffered {
                w.u64(b);
            }
            w.bytes(bytes);
        };
        for (&pos, p) in rows.iter() {
            let buffered: Vec<u64> = p
                .outlets
                .iter()
                .map(|o| {
                    o.index
                        .filter(|_| !p.kind.is_load())
                        .map_or(0, |i| factory.plant.grid().fuel(i))
                })
                .collect();
            put(pos, p.kind, p.last_ms, &buffered, &p.device.save());
        }
        for (&pos, s) in &self.pending {
            if !rows.contains_key(&pos) {
                put(pos, s.kind, s.last_ms, &s.buffered, &s.bytes);
            }
        }
        w.finish()
    }

    /// 读回 [`Self::save`] 的字节，设备等结构成形后接手。
    ///
    /// 每台设备的状态带长度，读不出的那一台单独跳过（成形后按新设备接手），返回值逐台说明原因。
    /// 版本不认识、字节被截断或尾部多余时分不清记录边界，整体拒绝，站点保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<Vec<String>, String> {
        let cut = |_| "设备存档被截断".to_string();
        let mut r = Reader::new(bytes);
        if r.u8().map_err(cut)? != VERSION {
            return Err("未知的设备存档版本".into());
        }
        let mut pending = std::collections::BTreeMap::new();
        let mut skipped = Vec::new();
        for _ in 0..r.u32().map_err(cut)? {
            let pos = r.pos().map_err(cut)?;
            let tag = r.u8().map_err(cut)?;
            let last_ms = r.u64().map_err(cut)?;
            let n = usize::from(r.u8().map_err(cut)?);
            let mut buffered = Vec::with_capacity(n);
            for _ in 0..n {
                buffered.push(r.u64().map_err(cut)?);
            }
            let state = r.bytes().map_err(cut)?.to_vec();
            let at = format!("({}, {}, {})", pos.x, pos.y, pos.z);
            let Some(kind) = Kind::from_tag(tag) else {
                skipped.push(format!("{at}：未知的设备种类 {tag}"));
                continue;
            };
            if kind.restore(&state).is_none() {
                skipped.push(format!("{at}：{kind:?} 的状态无效"));
                continue;
            }
            if pending.contains_key(&pos) {
                skipped.push(format!("{at}：同一位置有两条记录"));
                continue;
            }
            pending.insert(
                pos,
                Saved {
                    kind,
                    bytes: state,
                    last_ms,
                    buffered,
                },
            );
        }
        if !r.is_empty() {
            return Err("设备存档尾部多余".into());
        }
        self.pending = pending;
        Ok(skipped)
    }
}
