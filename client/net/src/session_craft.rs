//! 联机会话的合成类发送入口：取成品、清合成格、丢出、创造取物与带朝向放置。回执与失败走统一的
//! `SessionEvent::CommandAck` 与 `SessionEvent::CommandErr`，按返回的预测号对应。

use crate::{NetSession, PredictionId, SessionCmd};
use mw_world::Coord;

impl NetSession {
    /// 取 `dim` 边长合成格的成品，`mode` 0 做一份放到光标、1 反复做。
    pub fn craft(&self, dim: u8, mode: u8) -> Option<PredictionId> {
        self.send(SessionCmd::Craft { dim, mode })
    }

    /// 创造物品栏取物。
    pub fn palette(&self, item: u32, button: u8) -> Option<PredictionId> {
        self.send(SessionCmd::Palette { item, button })
    }

    /// 点击 `pos` 的 `face` 面放置手持方块，`look` 是放置环境编码（或 `LOOK_NONE`）。
    pub fn use_block(&self, pos: [Coord; 3], face: u8, look: u8) -> Option<PredictionId> {
        self.send(SessionCmd::UseBlock {
            pos,
            face,
            hand: 0,
            look,
        })
    }
}
