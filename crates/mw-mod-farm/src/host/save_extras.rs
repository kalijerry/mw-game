//! 农田存档里按格子记时刻的尾段：洒水壶浇过的地（`MWC1`）和舀过的蜂巢（`MWH1`）。

use super::save::{read_pos, write_pos};
use mw_genome::{Dec, Enc};
use mw_world::BlockPos;

const WATERED_V1: u32 = u32::from_le_bytes(*b"MWC1");
const SCOOPED_V1: u32 = u32::from_le_bytes(*b"MWH1");

/// 按格子记的时刻。
#[derive(Default)]
pub struct Extras {
    /// 浇过水的地与到期时刻。
    pub watered: Vec<(BlockPos, u64)>,
    /// 舀过的蜂巢与上次舀的时刻。
    pub scooped: Vec<(BlockPos, u64)>,
}

impl Extras {
    pub(super) fn write(&self, e: &mut Enc) {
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
