//! 振动无线感应与信号探测：[`SignalProbe`]、[`Site::emit_vibration`] 以及扩展状态的存档编解码。

use crate::extra_blocks::COPPER_BULB_TIERS;
use crate::piece::Piece;
use crate::site::Site;
use crate::site_extra::ExtraState;
use mw_save::{Reader, Writer};
use mw_signal::{
    line_blocked_by_wool, offset_cell_checked, sensor_accepts, within_vibration_radius, Cell,
    FACES, MAX_LEVEL, MAX_RESONANCE_HOPS, MAX_VIBRATION_EVENTS_PER_STEP, VIBRATION_RADIUS,
};
use mw_world::BlockPos;
use std::collections::{BTreeSet, VecDeque};

/// 振动传感器触发后保持点亮与输出的步数（10 步 = 500ms）。
pub const VIBRATION_PULSE_STEPS: u64 = 10;
const MAX_EXTRA_SAVE: u32 = 1_000_000;

/// 某格电路方块的实时探测信息（供准星与 F3 面板显示）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SignalProbe {
    /// 当前模拟强度（0–15）。
    pub level: u8,
    /// 延时元件是否被侧面延时/比较强信号锁定。
    pub locked: bool,
    /// 比较/相减元件读取到的外部背面模拟强度（0–15）。
    pub back_analog: u8,
    /// 振动传感器最近一次触发的频率（1–15）。
    pub vibration_freq: Option<u8>,
    /// 调谐振动传感器当前侧向选频（0 表示不限频，1–15 表示精确匹配）。
    pub tuned_filter: Option<u8>,
    /// 铜灯当前点亮态与对应氧化亮度（15 / 12 / 8 / 4）。
    pub bulb: Option<(bool, u8)>,
}

impl Site {
    /// 查询 `cell` 的实时探测快照；非电路方块返回 `None`。
    pub fn signal_probe(&self, cell: Cell) -> Option<SignalProbe> {
        let shown = self.shown.get(&cell);
        let piece = shown.map(|s| s.piece);
        if piece.is_none() && self.circuit.part(cell).is_none() {
            return None;
        }
        let tuned_filter = match piece {
            Some(Piece::TunedVibrationSensor { front, .. }) => Some(self.tuned_filter(cell, front)),
            _ => None,
        };
        let bulb = match piece {
            Some(Piece::CopperBulb { tier, .. }) => {
                let lit = self.extra.bulb_lit.contains(&cell);
                let brightness = COPPER_BULB_TIERS[usize::from(tier) % COPPER_BULB_TIERS.len()].1;
                Some((lit, if lit { brightness } else { 0 }))
            }
            _ => None,
        };
        Some(SignalProbe {
            level: self.circuit.level(cell),
            locked: self.circuit.is_locked(cell),
            back_analog: self.circuit.back_analog(cell),
            vibration_freq: self.extra.vibration_freq.get(&cell).copied(),
            tuned_filter,
            bulb,
        })
    }

    /// 发出一条振动事件（频率 1–15），经过布块/羊毛隔音检查与有界共鸣晶块转发。
    pub fn emit_vibration(&mut self, origin: Cell, freq: u8, is_wool: impl Fn(Cell) -> bool) {
        if self.extra.vibration_sensors.is_empty() || !(1..=MAX_LEVEL).contains(&freq) {
            return;
        }
        if self.extra.last_events >= MAX_VIBRATION_EVENTS_PER_STEP {
            return;
        }
        self.extra.last_events += 1;
        let mut queue: VecDeque<(Cell, u8)> = VecDeque::from([(origin, 0)]);
        let mut seen_crystals: BTreeSet<Cell> = BTreeSet::new();
        let until = self.done.unwrap_or(0) + 1 + VIBRATION_PULSE_STEPS;
        while let Some((src, hops)) = queue.pop_front() {
            let sensors: Vec<(Cell, Option<u8>)> = self
                .extra
                .vibration_sensors
                .iter()
                .map(|(&c, &f)| (c, f))
                .collect();
            for (sensor, front_opt) in sensors {
                if !within_vibration_radius(src, sensor, VIBRATION_RADIUS) {
                    continue;
                }
                if let Some(front) = front_opt {
                    let filter = self.tuned_filter(sensor, front);
                    if !sensor_accepts(freq, filter) {
                        continue;
                    }
                }
                if line_blocked_by_wool(src, sensor, &is_wool) {
                    continue;
                }
                self.extra.vibration_until.insert(sensor, until);
                self.extra.vibration_freq.insert(sensor, freq);
                self.circuit.set_source(sensor, freq);
                self.enqueue(sensor);
                if hops < MAX_RESONANCE_HOPS {
                    for face in 0..FACES.len() {
                        if let Some(adj) = offset_cell_checked(sensor, face) {
                            if self.extra.crystals.contains(&adj) && seen_crystals.insert(adj) {
                                queue.push_back((adj, hops + 1));
                            }
                        }
                    }
                }
            }
        }
    }

    /// 调谐振动传感器从两侧读到的最高信号强度（1–15 选频，0 表示接收全频）。
    pub(crate) fn tuned_filter(&self, cell: Cell, front: u8) -> u8 {
        let side_faces = match front & 3 {
            0 | 2 => [0, 1],
            _ => [4, 5],
        };
        side_faces
            .into_iter()
            .filter_map(|f| offset_cell_checked(cell, f))
            .map(|c| self.circuit.level(c))
            .max()
            .unwrap_or(0)
            .min(MAX_LEVEL)
    }

    pub(crate) fn release_vibrations(&mut self, step: u64) {
        self.extra.last_events = 0;
        let due: Vec<Cell> = self
            .extra
            .vibration_until
            .iter()
            .filter(|(_, &until)| until <= step)
            .map(|(&c, _)| c)
            .collect();
        for cell in due {
            self.extra.vibration_until.remove(&cell);
            self.circuit.set_source(cell, 0);
            self.enqueue(cell);
        }
    }
}

fn put_set(w: &mut Writer, set: &BTreeSet<Cell>) {
    w.u32(set.len() as u32);
    for &[x, y, z] in set {
        w.pos(BlockPos::new(x, y, z));
    }
}

fn read_set(r: &mut Reader<'_>) -> Result<BTreeSet<Cell>, String> {
    let n = r.u32()?;
    if n > MAX_EXTRA_SAVE {
        return Err("扩展信号状态集合超出上限".into());
    }
    (0..n)
        .map(|_| r.pos().map(|p| [p.x, p.y, p.z]))
        .collect::<Result<_, _>>()
}

impl ExtraState {
    pub(crate) fn save(&self, w: &mut Writer) {
        put_set(w, &self.bulb_lit);
        put_set(w, &self.bulb_powered);
        let iron: BTreeSet<Cell> = self
            .iron_doors
            .symmetric_difference(&self.iron_retry)
            .copied()
            .collect();
        put_set(w, &iron);
        w.u32(self.vibration_until.len() as u32);
        for (&[x, y, z], &until) in &self.vibration_until {
            w.pos(BlockPos::new(x, y, z)).u64(until);
        }
        w.u32(self.vibration_freq.len() as u32);
        for (&[x, y, z], &freq) in &self.vibration_freq {
            w.pos(BlockPos::new(x, y, z)).u8(freq);
        }
        w.u32(self.trapped_counts.len() as u32);
        for (&[x, y, z], &count) in &self.trapped_counts {
            w.pos(BlockPos::new(x, y, z)).u8(count);
        }
    }

    pub(crate) fn load(&mut self, r: &mut Reader<'_>, done: u64) -> Result<(), String> {
        self.bulb_lit = read_set(r)?;
        self.bulb_powered = read_set(r)?;
        self.iron_doors = read_set(r)?;
        let n_vib = r.u32()?;
        if n_vib > MAX_EXTRA_SAVE {
            return Err("振动脉冲集合超出上限".into());
        }
        for _ in 0..n_vib {
            let p = r.pos()?;
            let until = r.u64()?;
            if until > done + 1 + VIBRATION_PULSE_STEPS {
                return Err("振动结束时刻超出范围".into());
            }
            self.vibration_until.insert([p.x, p.y, p.z], until);
        }
        let n_freq = r.u32()?;
        if n_freq > MAX_EXTRA_SAVE {
            return Err("振动频率表超出上限".into());
        }
        for _ in 0..n_freq {
            let p = r.pos()?;
            let freq = r.u8()?;
            if !(1..=MAX_LEVEL).contains(&freq) {
                return Err("振动频率越界".into());
            }
            self.vibration_freq.insert([p.x, p.y, p.z], freq);
        }
        let n_trap = r.u32()?;
        if n_trap > MAX_EXTRA_SAVE {
            return Err("陷阱箱人数表超出上限".into());
        }
        for _ in 0..n_trap {
            let p = r.pos()?;
            let count = r.u8()?;
            if count > MAX_LEVEL {
                return Err("陷阱箱人数越界".into());
            }
            self.trapped_counts.insert([p.x, p.y, p.z], count);
        }
        Ok(())
    }
}
