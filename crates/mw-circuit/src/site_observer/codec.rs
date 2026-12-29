//! `Observers` 的字节编解码，供 `signal-circuit` v4 存档复用。

use super::{ObserverEntry, Observers};
use mw_save::{Reader, Writer};
use mw_signal::{DispenserState, ObserverState};
use mw_world::BlockPos;

impl Observers {
    pub(crate) fn save(&self, w: &mut Writer) {
        w.u32(self.entries.len() as u32);
        for (&[x, y, z], entry) in &self.entries {
            w.pos(BlockPos::new(x, y, z));
            w.u8(entry.front);
            w.u32(entry.state.last_block());
            w.u8(u8::from(entry.pulsing));
            w.u8(u8::from(entry.front_pulsing));
            w.u8(u8::from(entry.initialized));
        }
        w.u32(self.pending.len() as u32);
        for (&[x, y, z], &block_id) in &self.pending {
            w.pos(BlockPos::new(x, y, z)).u32(block_id);
        }
        w.u32(self.emitters.len() as u32);
        for (&[x, y, z], state) in &self.emitters {
            w.pos(BlockPos::new(x, y, z)).u32(state.next_slot() as u32);
        }
    }

    pub(crate) fn load(r: &mut Reader<'_>) -> Result<Self, String> {
        let mut out = Self::default();
        let n_obs = r.u32()?;
        for _ in 0..n_obs {
            let BlockPos { x, y, z } = r.pos()?;
            let cell = [x, y, z];
            let front = r.u8()?;
            if front >= 6 {
                return Err(format!("侦测器朝向越界：{front}"));
            }
            let last_block = r.u32()?;
            let pulsing = match r.u8()? {
                0 => false,
                1 => true,
                _ => return Err("侦测器脉冲标志无效".into()),
            };
            let front_pulsing = match r.u8()? {
                0 => false,
                1 => true,
                _ => return Err("侦测器正面脉冲标志无效".into()),
            };
            let initialized = match r.u8()? {
                0 => false,
                1 => true,
                _ => return Err("侦测器初始化标志无效".into()),
            };
            let entry = ObserverEntry {
                front,
                state: ObserverState::new(last_block),
                pulsing,
                front_pulsing,
                initialized,
            };
            if let Some(front_cell) = entry.front_cell(cell) {
                out.watch(cell, front_cell);
            }
            out.entries.insert(cell, entry);
        }
        let n_pending = r.u32()?;
        for _ in 0..n_pending {
            let BlockPos { x, y, z } = r.pos()?;
            let block_id = r.u32()?;
            out.pending.insert([x, y, z], block_id);
        }
        let n_emitters = r.u32()?;
        for _ in 0..n_emitters {
            let BlockPos { x, y, z } = r.pos()?;
            let next_slot = r.u32()? as usize;
            out.emitters
                .insert([x, y, z], DispenserState::with_next_slot(next_slot));
        }
        Ok(out)
    }
}
