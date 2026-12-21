//! 缺电时谁先开工：先按档位，同档里等得最久的先开。

use crate::machine::Machine;

/// 供电档位，数值越靠前越晚被甩掉。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum PowerClass {
    /// 保电。
    Protected,
    #[default]
    Normal,
    /// 后台，缺电时最先停。
    Background,
}

impl PowerClass {
    pub(crate) fn code(self) -> u8 {
        self as u8
    }

    pub(crate) fn from_code(code: u8) -> Option<Self> {
        [Self::Protected, Self::Normal, Self::Background]
            .into_iter()
            .find(|c| c.code() == code)
    }
}

/// 一台机器在供电队伍里的位置。进存档，读档后队伍顺序不变。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Turn {
    pub class: PowerClass,
    /// 因缺电没开上工的起始游戏时刻；没在等为 `None`。
    pub waiting_since: Option<u64>,
}

impl Machine {
    pub fn power_turn(&self) -> Turn {
        self.turn
    }

    pub fn set_power_class(&mut self, class: PowerClass) {
        self.turn.class = class;
    }
}
