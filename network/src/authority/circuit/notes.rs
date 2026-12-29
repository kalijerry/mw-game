//! 音符盒权威执行、音高存档与同维邻近玩家同步（单机与联机共用，无音频设备依赖）。

mod sync;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_intent;

pub(in crate::authority) use sync::{run_intent, status_lines, SYSTEM};

use super::super::state::AuthorityState;
use super::super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, Result};
use mw_circuit::{
    resolve_note_voice, Cell, Change, NoteBank, NoteEvent, NotePitch, NoteVoice, NOTE_DOMAIN,
};
use mw_sandbox::signal_names::is_note_block;
use mw_save::StateStore;
use mw_world::{BlockPos, Chunk, ChunkPos};
use std::collections::{BTreeMap, VecDeque};

/// 环形缓冲保留的事件上限。
const MAX_EVENT_LOG: usize = 64;

/// 单个维度的音符盒音高表与近期演奏事件队列。
#[derive(Clone, Debug, Default)]
pub(in crate::authority) struct NoteHost {
    bank: NoteBank,
    next_seq: u64,
    pub(super) events: VecDeque<NoteEvent>,
}

impl NoteHost {
    /// 读取 `authority-notes` 存档域；不存在时为空，损坏时拒服。
    pub(in crate::authority) fn open(store: &mut dyn StateStore) -> Result<Self> {
        let bank = match store.read_state(NOTE_DOMAIN)? {
            Some(bytes) => NoteBank::load(&bytes).map_err(|e| anyhow!("{NOTE_DOMAIN}: {e}"))?,
            None => NoteBank::new(),
        };
        Ok(Self {
            bank,
            next_seq: 0,
            events: VecDeque::new(),
        })
    }

    /// 写出 `authority-notes` 存档域；全空时删除该域，不增加空域字节。
    pub(in crate::authority) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        match self.bank.save() {
            Some(bytes) => store.write_state(NOTE_DOMAIN, &bytes)?,
            None => store.remove_state(NOTE_DOMAIN)?,
        }
        Ok(())
    }

    pub(super) fn pitch(&self, cell: Cell) -> NotePitch {
        self.bank.pitch(cell)
    }

    pub(super) fn tune(&mut self, cell: Cell) -> NotePitch {
        self.bank.tune(cell)
    }

    pub(super) fn remove(&mut self, cell: Cell) {
        self.bank.remove(cell);
    }

    pub(super) fn record(
        &mut self,
        at_ms: u64,
        cell: Cell,
        pitch: NotePitch,
        voice: NoteVoice,
    ) -> NoteEvent {
        self.next_seq = self.next_seq.saturating_add(1);
        let ev = NoteEvent {
            seq: self.next_seq,
            at_ms,
            cell,
            pitch,
            voice,
            color: mw_circuit::note_pitch_color(pitch),
        };
        while self.events.len() >= MAX_EVENT_LOG {
            self.events.pop_front();
        }
        self.events.push_back(ev);
        ev
    }

    #[cfg(test)]
    pub(in crate::authority) fn events(&self) -> &VecDeque<NoteEvent> {
        &self.events
    }

    #[cfg(test)]
    pub(in crate::authority) fn bank_is_empty(&self) -> bool {
        self.bank.is_empty()
    }
}

fn block_name_at<'a>(
    chunks: &BTreeMap<ChunkPos, Chunk>,
    names: &'a [String],
    pos: BlockPos,
) -> Option<&'a str> {
    let id = chunks.get(&pos.chunk())?.get(pos.local());
    names.get(id.0 as usize).map(String::as_str)
}

fn resolve_at(
    chunks: &BTreeMap<ChunkPos, Chunk>,
    names: &[String],
    cell: Cell,
) -> Option<NoteVoice> {
    let pos = BlockPos::new(cell[0], cell[1], cell[2]);
    let name = block_name_at(chunks, names, pos)?;
    if !is_note_block(name) {
        return None;
    }
    let above_pos = BlockPos::new(cell[0], cell[1].checked_add(1)?, cell[2]);
    // 正上方区块未加载时不误判为空气，避免未载入实体挡盖仍错误发声。
    let above = block_name_at(chunks, names, above_pos)?;
    let below = cell[1]
        .checked_sub(1)
        .and_then(|y| block_name_at(chunks, names, BlockPos::new(cell[0], y, cell[2])));
    resolve_note_voice(Some(above), below)
}

impl AuthorityState {
    /// 处理本刻信号上升沿触发的音符盒演奏。
    pub(in crate::authority) fn step_note_blocks(&mut self, signals: &[Change]) -> Result<()> {
        if signals.is_empty() {
            return Ok(());
        }
        let Some((_, terrain)) = self.dim.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID) else {
            return Ok(());
        };
        let names = &self.catalog.block_names;
        let mut fired: Vec<(Cell, NoteVoice)> = Vec::new();
        for change in signals {
            if change.old != 0 || change.new == 0 {
                continue;
            }
            if let Some(voice) = resolve_at(&terrain.chunks, names, change.cell) {
                fired.push((change.cell, voice));
            }
        }
        let now_ms = self.dim.world.now_ms();
        for (cell, voice) in fired {
            let pitch = self.dim.circuit.notes.pitch(cell);
            self.dim.circuit.notes.record(now_ms, cell, pitch, voice);
        }
        Ok(())
    }

    /// 右键调音：先校验目标格确为音符盒，再将半音步进 +1（0..=24 回绕），并在上方为空气或生物头颅时立即发声。
    pub(in crate::authority) fn tune_note_block(
        &mut self,
        cell: Cell,
    ) -> Option<(NotePitch, Option<NoteEvent>)> {
        let voice = {
            let (_, terrain) = self.dim.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID)?;
            let pos = BlockPos::new(cell[0], cell[1], cell[2]);
            if !block_name_at(&terrain.chunks, &self.catalog.block_names, pos)
                .is_some_and(is_note_block)
            {
                return None;
            }
            resolve_at(&terrain.chunks, &self.catalog.block_names, cell)
        };
        let pitch = self.dim.circuit.notes.tune(cell);
        let now_ms = self.dim.world.now_ms();
        let ev = voice.map(|v| self.dim.circuit.notes.record(now_ms, cell, pitch, v));
        Some((pitch, ev))
    }

    /// 左键敲击音符盒：不改变音高，直接按当前音高和周围材质触发演奏。
    pub(in crate::authority) fn strike_note_block(&mut self, cell: Cell) -> Option<NoteEvent> {
        let voice = self
            .dim
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .and_then(|(_, t)| resolve_at(&t.chunks, &self.catalog.block_names, cell))?;
        let pitch = self.dim.circuit.notes.pitch(cell);
        let now_ms = self.dim.world.now_ms();
        Some(self.dim.circuit.notes.record(now_ms, cell, pitch, voice))
    }
}
