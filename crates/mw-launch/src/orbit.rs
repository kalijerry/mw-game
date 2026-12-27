//! 一世界一座轨道站。每个返回批次先在站上交货，缺条件时留在飞行队列。

/// 一次在轨交接。舱段可乱序送达，四种齐备即自动对接。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cargo {
    /// 对接核心。
    Hub,
    /// 供电舱。
    Grid,
    /// 电解供氧舱。
    Air,
    /// 微重力实验舱。
    Lab,
    /// 电池包，可供三批。
    Batteries,
    /// 制氧用水，可供两批。
    Water,
    /// 一批微重力加工。
    Process,
}

/// 全部发射台共享的在轨库存。电和氧均按可供加工的批数计。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Orbit {
    /// 按核心、电、氧、实验舱的顺序记在低四位。
    pub modules: u8,
    /// 剩余供电批数。
    pub power: u64,
    /// 剩余供氧批数。
    pub oxygen: u64,
}

impl Orbit {
    /// 四舱已对接。
    pub fn ready(self) -> bool {
        self.modules == 15
    }

    pub(crate) fn can_process(self) -> bool {
        self.ready() && self.power != 0 && self.oxygen != 0
    }

    /// 只在全部条件满足时扣料，失败的批次仍由飞行队列持有。
    pub(crate) fn deliver(&mut self, cargo: Cargo) -> bool {
        match cargo {
            Cargo::Hub => self.modules |= 1,
            Cargo::Grid => self.modules |= 2,
            Cargo::Air => self.modules |= 4,
            Cargo::Lab => self.modules |= 8,
            Cargo::Batteries => self.power = self.power.saturating_add(3),
            Cargo::Water => self.oxygen = self.oxygen.saturating_add(2),
            Cargo::Process => {
                if !self.can_process() {
                    return false;
                }
                self.power -= 1;
                self.oxygen -= 1;
            }
        }
        true
    }
}
