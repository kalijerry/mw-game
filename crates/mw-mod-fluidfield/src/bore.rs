//! 钻井进尺：抽油机按“钻头加泥浆”的配方往下打，打到储层才出井口液。
//!
//! 流体名决定用的钻头和泥浆，料由配方在设备里扣；这里按机位记进尺，打成的井留在原地。

use crate::Wells;
use mw_fluidfield::reservoir::{Bit, Mud, Reservoir};
use mw_fluidfield::Field;
use mw_world::BlockPos;

/// 废泥浆的流体名与这一周期用的钻头、泥浆。
const BORES: [(&str, Bit, Mud); 6] = [
    ("bore_soft_light", Bit::Soft, Mud::Light),
    ("bore_soft_heavy", Bit::Soft, Mud::Heavy),
    ("bore_medium_light", Bit::Medium, Mud::Light),
    ("bore_medium_heavy", Bit::Medium, Mud::Heavy),
    ("bore_hard_light", Bit::Hard, Mud::Light),
    ("bore_hard_heavy", Bit::Hard, Mud::Heavy),
];

/// `name` 是钻进流体时给出钻头和泥浆。
pub(crate) fn bore_of(name: &str) -> Option<(Bit, Mud)> {
    BORES
        .iter()
        .find(|(bore, ..)| *bore == name)
        .map(|&(_, bit, mud)| (bit, mud))
}

pub(crate) fn names() -> impl Iterator<Item = &'static str> {
    BORES.iter().map(|&(name, ..)| name)
}

impl Wells {
    /// `pos` 处已经打下的深度，米。
    pub fn drilled(&self, pos: BlockPos) -> u32 {
        self.bores.get(&pos).copied().unwrap_or(0)
    }

    /// 钻一个周期，返回给出的废泥浆毫升数；井涌、已完井或脚下不是原油时为 0。
    pub(crate) fn bore(
        &mut self,
        pos: BlockPos,
        field: &Field,
        (bit, mud): (Bit, Mud),
        wanted: u32,
    ) -> u32 {
        let res = Reservoir::of(field);
        let done = self.drilled(pos);
        if field.fluid != "crude_oil" || done >= res.depth {
            return 0;
        }
        let metres = res.advance_per_cycle(mud, bit);
        if metres == 0 {
            return 0;
        }
        self.bores.insert(pos, (done + metres).min(res.depth));
        wanted
    }
}
