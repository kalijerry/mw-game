//! 支撑图的可选存档段。只写确定的展开顺序，下标表与邻接表不入档。
use super::{Scan, Strength, Structural, MAX_STRENGTH};
use crate::cells::arr;
use crate::MAX_CLUSTER_CELLS;
use mw_runtime::{Reader, Writer};
use mw_world::{BlockId, BlockPos, AIR};
use std::collections::BTreeSet;

pub(crate) const TAG: u8 = 0xF9;

fn write_set(w: &mut Writer, set: &BTreeSet<BlockPos>) {
    w.u32(set.len() as u32);
    for &p in set {
        w.pos(p);
    }
}

fn read_set(r: &mut Reader) -> Result<BTreeSet<BlockPos>, String> {
    let mut set = BTreeSet::new();
    for _ in 0..r.u32()? {
        let pos = r.pos()?;
        if !super::safe(pos) || set.last().is_some_and(|&prev| prev >= pos) {
            return Err("结构队列未严格升序".into());
        }
        set.insert(pos);
    }
    Ok(set)
}

impl Structural {
    pub(crate) fn encode(&self, w: &mut Writer) {
        let flags =
            u8::from(self.rules.structural_collapse) | (u8::from(self.rules.rigid_toppling) << 1);
        w.u8(TAG).u8(flags).u32(self.rules.materials.len() as u32);
        for (&id, m) in &self.rules.materials {
            w.u32(id.0).u8(m.bearing).u8(m.shear);
        }
        write_set(w, &self.pending);
        w.u32(self.waiting.len() as u32);
        for (&chunk, seeds) in &self.waiting {
            w.coords(chunk);
            write_set(w, seeds);
        }
        if let Some(scan) = &self.scan {
            w.u16(scan.nodes.len() as u16)
                .u16(scan.cursor as u16)
                .u8(u8::from(scan.clipped));
            for n in &scan.nodes {
                w.coords(arr(n.pos)).u32(n.id.0).u8(n.level);
            }
        } else {
            w.u16(0);
        }
    }

    pub(crate) fn decode(r: &mut Reader) -> Result<Box<Self>, String> {
        let mut s = Self::default();
        let flags = r.u8()?;
        if !(1..=3).contains(&flags) {
            return Err("结构开关错误".into());
        }
        s.rules.structural_collapse = flags & 1 != 0;
        s.rules.rigid_toppling = flags & 2 != 0;
        for _ in 0..r.u32()? {
            let id = BlockId(r.u32()?);
            let m = Strength {
                bearing: r.u8()?,
                shear: r.u8()?,
            };
            if s.rules.materials.insert(id, m).is_some() {
                return Err("结构材质重复".into());
            }
        }
        s.pending = read_set(r)?;
        for _ in 0..r.u32()? {
            let chunk = r.coords()?;
            let seeds = read_set(r)?;
            if seeds.is_empty() || s.waiting.insert(chunk, seeds).is_some() {
                return Err("结构等待区块错误".into());
            }
        }
        let len = r.u16()? as usize;
        if len > 0 {
            let cursor = r.u16()? as usize;
            let clipped = r.u8()?;
            if len > MAX_CLUSTER_CELLS || cursor >= len || clipped > 1 {
                return Err("结构扫描进度错误".into());
            }
            for i in 0..len {
                let p = r.pos()?;
                let id = BlockId(r.u32()?);
                let level = r.u8()?;
                if !super::safe(p)
                    || level > MAX_STRENGTH
                    || (i >= cursor && level != 0)
                    || id == AIR
                    || !s.rules.materials.contains_key(&id)
                {
                    return Err("结构节点错误".into());
                }
                let scan = s.scan.get_or_insert_with(|| Scan::start(p, id));
                if i > 0 && scan.insert(p, id).is_none() {
                    return Err("结构节点重复或超界".into());
                }
                scan.nodes[i].level = level;
            }
            let scan = s.scan.as_mut().unwrap();
            scan.cursor = cursor;
            scan.clipped = clipped != 0;
            if !s.pending.contains(&scan.seed()) || !scan.restore_edges() {
                return Err("结构队列与扫描不符".into());
            }
        }
        Ok(Box::new(s))
    }
}
