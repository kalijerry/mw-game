//! 各炉的炉型：放置时按方块名登记，随存档保存，重启后照旧分流。

use super::{ChestHost, FurnaceKind, FurnaceSim};
use mw_coord::Coord;
use std::collections::BTreeMap;
use std::sync::{MutexGuard, PoisonError};

/// 炉型的存档域名：每条是三个坐标和一个炉型字节，只记炼矿炉和烤食炉。
pub(in crate::authority) const KINDS_STATE: &str = "furnace_kinds";

type Kinds = BTreeMap<[Coord; 3], FurnaceKind>;

impl FurnaceSim {
    fn kinds(&self) -> MutexGuard<'_, Kinds> {
        self.kinds.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn kinds_mut(&mut self) -> &mut Kinds {
        self.kinds.get_mut().unwrap_or_else(PoisonError::into_inner)
    }
}

impl ChestHost {
    /// 按方块名登记 `pos` 处的炉型；非熔炉方块返回 `None`。
    pub(in crate::authority) fn register_furnace_block(
        &self,
        pos: [Coord; 3],
        block_name: &str,
    ) -> Option<FurnaceKind> {
        let kind = FurnaceKind::from_block_name(block_name)?;
        if kind == FurnaceKind::Standard {
            self.sim.kinds().remove(&pos);
        } else {
            self.sim.kinds().insert(pos, kind);
        }
        Some(kind)
    }

    /// 读回存档里的炉型。
    pub(in crate::authority) fn load_kinds(&mut self, bytes: &[u8]) -> Result<(), &'static str> {
        const WORD: usize = std::mem::size_of::<Coord>();
        let rows = bytes.chunks_exact(3 * WORD + 1);
        if !rows.remainder().is_empty() {
            return Err("长度不对");
        }
        for row in rows {
            let mut pos: [Coord; 3] = [0; 3];
            for (axis, at) in pos.iter_mut().zip(row.chunks_exact(WORD)) {
                *axis = Coord::from_le_bytes(at.try_into().map_err(|_| "长度不对")?);
            }
            let kind = match row[3 * WORD] {
                1 => FurnaceKind::Blast,
                2 => FurnaceKind::Smoker,
                _ => return Err("炉型不认识"),
            };
            self.sim.kinds().insert(pos, kind);
            self.containers.set_furnace_kind(pos, kind);
        }
        Ok(())
    }

    /// 要写进存档的炉型。
    pub(in crate::authority) fn encode_kinds(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for (pos, kind) in self.sim.kinds().iter() {
            out.extend(pos.iter().flat_map(|c| c.to_le_bytes()));
            out.push(if *kind == FurnaceKind::Blast { 1 } else { 2 });
        }
        out
    }

    /// 查询 `pos` 处的炉型；未登记的一律按 [`FurnaceKind::Standard`] 处理。
    pub(super) fn furnace_kind(&self, pos: [Coord; 3]) -> FurnaceKind {
        self.sim
            .kinds()
            .get(&pos)
            .copied()
            .unwrap_or(FurnaceKind::Standard)
    }
}
