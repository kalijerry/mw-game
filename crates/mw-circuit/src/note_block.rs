//! 音符盒纯规则：音色与生物头颅判定、25 半音调音色环、演奏事件与稀疏存档状态。
//!
//! 本模块不依赖音频设备或墙钟，世界坐标统一使用 64 位 [`Cell`]。

mod matchers;
mod voices;

pub use matchers::{head_voice_for_block, instrument_for_block, resolve_note_voice};
pub use voices::{HeadVoice, NoteInstrument, NoteVoice};

use mw_save::{Reader, Writer};
use mw_signal::{Cell, NotePitch};
use mw_world::BlockPos;
use std::collections::BTreeMap;
use std::f32::consts::TAU;

/// 音符盒音高状态的存档域名，每个维度一份；全空时不写入。
pub const NOTE_DOMAIN: &str = "authority-notes";

const VERSION: u8 = 1;

/// 根据半音档位（0..=24）计算平滑色环 RGB 颜色（`0.0..=1.0`），用于音符粒子变色。
pub fn note_pitch_color(pitch: NotePitch) -> [f32; 3] {
    let phase = f32::from(pitch.value()) / f32::from(NotePitch::MAX);
    let ch = |shift: f32| (TAU * (phase + shift)).sin() * 0.5 + 0.5;
    [ch(0.0), ch(1.0 / 3.0), ch(2.0 / 3.0)]
}

/// 一次已触发的音符盒演奏事件，供客户端空间音频与变色音符粒子消费。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteEvent {
    /// 维度内单调递增事件序号，用于去重与网络同步。
    pub seq: u64,
    /// 触发时的游戏时间（毫秒）。
    pub at_ms: u64,
    /// 音符盒的 64 位世界格子坐标。
    pub cell: Cell,
    /// 演奏半音（0..=24）。
    pub pitch: NotePitch,
    /// 乐器音色或生物头颅叫声。
    pub voice: NoteVoice,
    /// 对应的粒子 RGB 颜色。
    pub color: [f32; 3],
}

/// 稀疏音符盒音高存储：未调过音的音符盒默认为半音 0。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NoteBank {
    pitches: BTreeMap<Cell, NotePitch>,
}

impl NoteBank {
    /// 创建空的音高表。
    pub fn new() -> Self {
        Self::default()
    }

    /// 读取指定格的半音档位，未记录时返回 `0`。
    pub fn pitch(&self, cell: Cell) -> NotePitch {
        self.pitches.get(&cell).copied().unwrap_or_default()
    }

    /// 设置指定格的半音档位；设为 `0` 时移除稀疏条目。
    pub fn set_pitch(&mut self, cell: Cell, pitch: NotePitch) {
        if pitch.value() == 0 {
            self.pitches.remove(&cell);
        } else {
            self.pitches.insert(cell, pitch);
        }
    }

    /// 右键调音：将半音加一并在 24 后回绕到 0，返回新档位。
    pub fn tune(&mut self, cell: Cell) -> NotePitch {
        let next = self.pitch(cell).next();
        self.set_pitch(cell, next);
        next
    }

    /// 方块拆除或被替换时清除其音高记录。
    pub fn remove(&mut self, cell: Cell) -> Option<NotePitch> {
        self.pitches.remove(&cell)
    }

    /// 稀疏表是否为空。
    pub fn is_empty(&self) -> bool {
        self.pitches.is_empty()
    }

    /// 已调音的音符盒数量。
    pub fn len(&self) -> usize {
        self.pitches.len()
    }

    /// 编码为存档字节；全空时返回 `None`，避免额外空域开销。
    pub fn save(&self) -> Option<Vec<u8>> {
        if self.pitches.is_empty() {
            return None;
        }
        let mut w = Writer::new();
        w.u8(VERSION).u32(self.pitches.len() as u32);
        for (&[x, y, z], &pitch) in &self.pitches {
            w.pos(BlockPos::new(x, y, z)).u8(pitch.value());
        }
        Some(w.finish())
    }

    /// 从存档字节恢复音高表；拒绝未知版本、越界半音或多余字节。
    pub fn load(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        let version = r.u8()?;
        if version != VERSION {
            return Err(format!("不支持的音符盒存档版本 {version}"));
        }
        let count = r.u32()?;
        let mut pitches = BTreeMap::new();
        for _ in 0..count {
            let p = r.pos()?;
            let raw = r.u8()?;
            let pitch = NotePitch::new(raw).ok_or_else(|| format!("音符盒半音越界：{raw}"))?;
            if pitch.value() > 0 {
                pitches.insert([p.x, p.y, p.z], pitch);
            }
        }
        if !r.is_empty() {
            return Err("音符盒存档有多余字节".into());
        }
        Ok(Self { pitches })
    }
}
