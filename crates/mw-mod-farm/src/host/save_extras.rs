//! 农田存档尾段：浇水时刻、采蜂时刻和按耕地保存的连作历史。

use super::save::{read_pos, write_pos};
use mw_genome::{Dec, Enc};
use mw_world::BlockPos;

const WATERED_V1: u32 = u32::from_le_bytes(*b"MWC1");
const SCOOPED_V1: u32 = u32::from_le_bytes(*b"MWH1");

const ROTATION_V1: u32 = u32::from_le_bytes(*b"MWR1");
pub(super) type History = std::collections::BTreeMap<BlockPos, (&'static str, u8)>;

/// 按格子记的时刻和轮作历史。
#[derive(Default)]
pub struct Extras {
    /// 作物名与连作次数。旧档没有这一段，下一次收获按首茬算。
    pub history: History,
    /// 浇过水的地与到期时刻。
    pub watered: Vec<(BlockPos, u64)>,
    /// 舀过的蜂巢与上次舀的时刻。
    pub scooped: Vec<(BlockPos, u64)>,
}

impl Extras {
    pub(super) fn write(&self, e: &mut Enc) {
        if !self.history.is_empty() {
            e.u32(ROTATION_V1).u32(self.history.len() as u32);
            for (&pos, &(crop, count)) in &self.history {
                write_pos(e, pos);
                e.str(crop).u8(count);
            }
        }
        for (tag, list) in [(WATERED_V1, &self.watered), (SCOOPED_V1, &self.scooped)] {
            if list.is_empty() {
                continue;
            }
            e.u32(tag).u32(list.len() as u32);
            for (pos, at) in list {
                write_pos(e, *pos);
                e.u64(*at);
            }
        }
    }

    /// 读 `tag` 开头的尾段；不认识的标记返回错误。
    pub(super) fn read(&mut self, tag: u32, d: &mut Dec<'_>) -> Result<(), String> {
        if tag == ROTATION_V1 {
            for _ in 0..d.u32()? {
                let pos = read_pos(d)?;
                let id = d.str()?;
                let crop = super::FIELD_CROPS
                    .iter()
                    .find(|c| c.id == id)
                    .ok_or("轮作记录作物未知")?;
                let n = d.u8()?;
                if !(1..=3).contains(&n) || self.history.insert(pos, (crop.id, n)).is_some() {
                    return Err("轮作记录无效".into());
                }
            }
            return Ok(());
        }
        let list = match tag {
            WATERED_V1 => &mut self.watered,
            SCOOPED_V1 => &mut self.scooped,
            _ => return Err("未知的农田存档尾段".into()),
        };
        for _ in 0..d.u32()? {
            list.push((read_pos(d)?, d.u64()?));
        }
        Ok(())
    }
}
