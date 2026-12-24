//! 从 `tools_animated_doors_later` 拆出：`button_pulse`、`new`、`interact` 等。

use super::*;

/// 按钮：按下即输出短脉冲；脉冲时长说明列未给，规则只给“按下这一刻是否输出”。
pub fn button_pulse(pressed: bool) -> bool {
    pressed
}

impl Door {
    /// 关着的新门。
    pub fn new(material: Material) -> Self {
        Self {
            material,
            open: false,
        }
    }

    /// 玩家交互：木门直接切换；钢门要带钥匙，或正有信号（信号开门见 [`Door::set_signal`]）。
    /// 返回交互是否生效。
    pub fn interact(&mut self, has_key: bool, signal: bool) -> bool {
        if self.material == Material::Steel && !has_key && !signal {
            return false;
        }
        self.open = !self.open;
        true
    }

    /// 信号直接决定开合（有信号开、无信号关）；木门无信号接口，返回 false。
    pub fn set_signal(&mut self, signal: bool) -> bool {
        if self.material == Material::Wood {
            return false;
        }
        self.open = signal;
        true
    }
}

impl SlidingDoor {
    /// 开门，总能成功。
    pub fn open(&mut self) {
        self.open = true;
    }

    /// 关门；门内实体数大于 0 时保持开着并返回 `Err(Blocked)`。
    pub fn close(&mut self, entities_inside: usize) -> Result<(), Blocked> {
        if entities_inside > 0 {
            return Err(Blocked);
        }
        self.open = false;
        Ok(())
    }
}

impl Curtain {
    /// 拉上的新布帘。
    pub fn new(dye: Dye) -> Self {
        Self { dye, open: false }
    }

    /// 右键开合。
    pub fn toggle(&mut self) {
        self.open = !self.open;
    }

    /// 是否挡视线：拉上才挡。
    pub fn blocks_sight(&self) -> bool {
        !self.open
    }

    /// 是否挡移动：布帘始终不挡，开合不改变。
    pub fn blocks_movement(&self) -> bool {
        false
    }
}

impl Clock {
    /// 周期取 1 至 600 秒，越界返回 `None`。
    pub fn new(secs: u32, mode: ClockMode) -> Option<Clock> {
        if !(CLOCK_MIN_S..=CLOCK_MAX_S).contains(&secs) {
            return None;
        }
        Some(Clock {
            period_ms: u64::from(secs) * 1000,
            mode,
        })
    }

    /// 周期，毫秒。
    pub fn period_ms(&self) -> u64 {
        self.period_ms
    }

    /// 游戏时间区间 `(from_ms, to_ms]` 内发出的脉冲数；与更新频率无关。
    pub fn pulses(&self, from_ms: u64, to_ms: u64) -> u64 {
        to_ms / self.period_ms - from_ms / self.period_ms
    }

    /// 持续信号模式下，游戏时间 `at_ms` 时的电平。
    pub fn level(&self, at_ms: u64) -> bool {
        (at_ms / self.period_ms) % 2 == 1
    }
}
