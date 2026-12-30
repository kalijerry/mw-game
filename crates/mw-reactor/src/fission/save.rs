//! 裂变堆芯状态的二进制编解码（标签 `1`）。
use super::*;
use crate::codec::{Dec, DecodeError, Enc};

impl Core {
    /// 将当前堆芯状态编码为存档字节（失效冷却剂缓存块以寿命值 `1` 保存）。
    pub fn encode(&self) -> Vec<u8> {
        let mut e = Enc::new(1);
        e.byte(self.mode as u8);
        e.byte(self.manual_stop as u8);
        e.word(self.shell_x24 as u64);
        e.byte(self.half_mu as u8);
        for r in 0..ROWS {
            for c in 0..COLS {
                e.byte(self.layout.cells[r][c] as u8);
                let spent = self.layout.cells[r][c] == Cell::Coolant && self.coolant_spent(r, c);
                e.word(if spent { 1 } else { self.life[r][c] });
            }
        }
        e.finish()
    }

    /// 从 [`Core::encode`] 生成的字节恢复堆芯状态，校验元件、寿命与温度阈值区间。
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let mut d = Dec::new(bytes, 1)?;
        let mode = match d.byte()? {
            0 => Mode::Full,
            1 => Mode::Derated,
            2 => Mode::Stopped,
            _ => return Err(DecodeError::Invalid),
        };
        let manual_stop = d.flag()?;
        let shell_x24 = d.word()? as i64;
        let half_mu = d.flag()?;
        let mut layout = Layout::default();
        let mut life = [[0; COLS]; ROWS];
        let mut spent_coolant = 0;
        for (r, (cells, row)) in layout.cells.iter_mut().zip(&mut life).enumerate() {
            for (c, (cell, value)) in cells.iter_mut().zip(row).enumerate() {
                *cell = match d.byte()? {
                    0 => Cell::Empty,
                    1 => Cell::Rod,
                    2 => Cell::Moderator,
                    3 => Cell::Sink,
                    4 => Cell::Plating,
                    5 => Cell::Coolant,
                    6 => Cell::ZircRod,
                    7 => Cell::Graphite,
                    8 => Cell::ControlBoron,
                    9 => Cell::ControlHafnium,
                    10 => Cell::Shield,
                    _ => return Err(DecodeError::Invalid),
                };
                *value = d.word()?;
                if *cell == Cell::Coolant && *value == 1 {
                    spent_coolant |= 1 << (r * COLS + c);
                    *value = 0;
                }
                if *value > ROD_LIFE_HALF_MS || !cell.wears() && *value != 0 {
                    return Err(DecodeError::Invalid);
                }
            }
        }
        d.finish()?;
        let l = layout.lines();
        let valid = match mode {
            Mode::Full => !manual_stop && shell_x24 < l.high,
            Mode::Derated => !manual_stop && (l.low + 1..l.stop).contains(&shell_x24),
            Mode::Stopped => manual_stop || shell_x24 > l.start,
        };
        if !valid || !(0..=capacity_mheat(layout.plates()) * 24).contains(&shell_x24) {
            return Err(DecodeError::Invalid);
        }
        Ok(Self {
            mode,
            manual_stop,
            shell_x24,
            half_mu,
            layout,
            life,
            spent_coolant,
        })
    }
}
