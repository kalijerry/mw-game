//! `base:voxel_sim` v1 的可选洞穴动态状态段编解码（标记字节 `0xFC`）。
//!
//! 为空时不写入任何字节，旧版 v1 空存档仍保持 36 字节不变；
//! 所有世界坐标均按 64 位 [`mw_runtime::Writer::coords`] / [`mw_runtime::Reader::coords`] 严格升序编码。

use crate::cave_sim::{
    BrittleIceEntry, CaveSimState, DripleafEntry, DripleafTilt, BRITTLE_MAX_STAGE,
};
use crate::cells::Pos;
use mw_runtime::{Reader, Writer};

/// 洞穴动态状态可选段标记字节（避开树叶 `0xFE`/`0xFD` 与流体类别字节）。
pub(crate) const CAVE_TAG: u8 = 0xFC;

fn ordered(prev: &mut Option<Pos>, r: &mut Reader) -> Result<Pos, String> {
    let p = r.coords()?;
    if prev.is_some_and(|q| q >= p) {
        return Err("洞穴模拟格未严格升序".into());
    }
    *prev = Some(p);
    Ok(p)
}

impl CaveSimState {
    pub(crate) fn encode(&self, w: &mut Writer) {
        if self.is_empty() {
            return;
        }
        w.u8(CAVE_TAG);
        w.u32(self.dripleafs.len() as u32);
        for (&p, e) in &self.dripleafs {
            w.coords(p)
                .u8(e.tilt as u8)
                .u64(e.due_ms)
                .u8(u8::from(e.resetting));
        }
        w.u32(self.brittle_ice.len() as u32);
        for (&p, e) in &self.brittle_ice {
            w.coords(p).u8(e.stage).u64(e.due_ms);
        }
        w.u32(self.icicles.len() as u32);
        for (&p, &due) in &self.icicles {
            w.coords(p).u64(due);
        }
        w.u32(self.budding.len() as u32);
        for (&p, &due) in &self.budding {
            w.coords(p).u64(due);
        }
        w.u32(self.pending_collapse.len() as u32);
        for &p in &self.pending_collapse {
            w.coords(p);
        }
    }

    pub(crate) fn decode_section(&mut self, r: &mut Reader) -> Result<(), String> {
        let n_leaf = r.u32()?;
        let mut prev = None;
        for _ in 0..n_leaf {
            let p = ordered(&mut prev, r)?;
            let tilt = DripleafTilt::from_u8(r.u8()?).ok_or("垂滴叶倾斜状态无效")?;
            let due_ms = r.u64()?;
            let resetting = match r.u8()? {
                0 => false,
                1 => true,
                _ => return Err("垂滴叶复位标记无效".into()),
            };
            self.dripleafs.insert(
                p,
                DripleafEntry {
                    tilt,
                    due_ms,
                    resetting,
                },
            );
        }
        let n_brittle = r.u32()?;
        let mut prev = None;
        for _ in 0..n_brittle {
            let p = ordered(&mut prev, r)?;
            let stage = r.u8()?;
            if stage == 0 || stage > BRITTLE_MAX_STAGE {
                return Err("脆冰开裂阶段无效".into());
            }
            let due_ms = r.u64()?;
            self.brittle_ice
                .insert(p, BrittleIceEntry { stage, due_ms });
        }
        let n_icicle = r.u32()?;
        let mut prev = None;
        for _ in 0..n_icicle {
            let p = ordered(&mut prev, r)?;
            self.icicles.insert(p, r.u64()?);
        }
        let n_bud = r.u32()?;
        let mut prev = None;
        for _ in 0..n_bud {
            let p = ordered(&mut prev, r)?;
            self.budding.insert(p, r.u64()?);
        }
        let n_col = r.u32()?;
        let mut prev = None;
        for _ in 0..n_col {
            self.pending_collapse.insert(ordered(&mut prev, r)?);
        }
        Ok(())
    }
}
