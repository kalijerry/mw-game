//! 守住岛：崖边蹲着走，打架不跳不冲，岛身不挖。

use crate::bot::Bot;
use crate::diary::Doing;
use mw_player::FrameInput;
use mw_world::BlockPos;

/// 岛面那一层，这一层和往下是立脚地。
const FLOOR: i64 = 64;

impl Bot {
    /// 蹲着走不出边；打架时的起跳和冲刺带着惯性，崖边收不住。
    pub(crate) fn guard(&self, mut input: FrameInput) -> FrameInput {
        if !self.sky {
            return input;
        }
        let fighting = self.diary.doing == Doing::Fight;
        if fighting {
            input.movement.jump = false;
        }
        if fighting || self.by_cliff() {
            input.movement.sneak = true;
            input.movement.sprint = false;
            input.sprint_pressed = false;
        }
        input
    }

    /// 挖了就在脚下开洞的岛身。
    pub(crate) fn holds_island(&self, at: BlockPos) -> bool {
        self.sky && at.y <= FLOOR && matches!(self.name(at), "base:grass" | "base:dirt")
    }
}
