//! 磁阱和转运瓶。

/// 主供电断了、又没有第二路时，后备电能撑多久。
const RESERVE_MILLIS: u64 = 60_000;
/// 转运瓶装上后能保多久。
pub const BOTTLE_LIMIT_MILLIS: u64 = 180_000;

/// 磁阱的大小。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrapSize {
    /// 装得少，出事丢得少，单位存量费电。
    Small,
    /// 装得多、省电，一次丢得也多。
    Large,
}

impl TrapSize {
    /// 最多存几份。
    pub fn capacity(self) -> u64 {
        match self {
            TrapSize::Small => 16,
            TrapSize::Large => 128,
        }
    }

    /// 保持磁场每秒耗电。
    pub fn hold_power(self) -> u64 {
        match self {
            TrapSize::Small => 60,
            TrapSize::Large => 240,
        }
    }
}

/// 磁阱此刻接到的东西。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Supply {
    /// 主供电。
    pub main: bool,
    /// 独立的第二路供电。
    pub second: bool,
    /// 独立冷源。
    pub cold: bool,
}

/// 一个磁阱。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trap {
    size: TrapSize,
    stored: u64,
    reserve: u64,
}

impl Trap {
    /// 空磁阱，后备电是满的。
    pub fn new(size: TrapSize) -> Self {
        Self {
            size,
            stored: 0,
            reserve: RESERVE_MILLIS,
        }
    }

    /// 按存档恢复；超过容量和后备上限的部分截掉。
    pub fn restore(size: TrapSize, stored: u64, reserve_millis: u64) -> Self {
        Self {
            size,
            stored: stored.min(size.capacity()),
            reserve: reserve_millis.min(RESERVE_MILLIS),
        }
    }

    /// 大小。
    pub fn size(&self) -> TrapSize {
        self.size
    }

    /// 现存份数。
    pub fn stored(&self) -> u64 {
        self.stored
    }

    /// 后备电还能撑的毫秒数。
    pub fn reserve_millis(&self) -> u64 {
        self.reserve
    }

    /// 存进去，返回装不下的份数。后备电耗尽时磁场没了，一份也收不下。
    pub fn put(&mut self, units: u64) -> u64 {
        if self.reserve == 0 {
            return units;
        }
        let take = units.min(self.size.capacity() - self.stored);
        self.stored += take;
        units - take
    }

    /// 取出最多 `units` 份。
    pub fn take(&mut self, units: u64) -> u64 {
        let got = units.min(self.stored);
        self.stored -= got;
        got
    }

    /// 推进 `millis` 毫秒，返回安全排空掉的份数（能量进吸收墙）。
    ///
    /// 有电且有冷时后备电回充；主供电和第二路都断、或冷源断了，吃后备电，
    /// 吃完排空。
    pub fn advance(&mut self, supply: Supply, millis: u64) -> u64 {
        if (supply.main || supply.second) && supply.cold {
            self.reserve = self.reserve.saturating_add(millis).min(RESERVE_MILLIS);
            return 0;
        }
        self.reserve = self.reserve.saturating_sub(millis);
        if self.reserve > 0 {
            return 0;
        }
        std::mem::take(&mut self.stored)
    }
}

/// 一只转运瓶。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bottle {
    units: u64,
    left: u64,
}

impl Bottle {
    /// 一只瓶最多装几份。
    pub const CAPACITY: u64 = 4;

    /// 瓶里的份数。
    pub fn units(&self) -> u64 {
        self.units
    }

    /// 还能保多久，毫秒。
    pub fn left_millis(&self) -> u64 {
        self.left
    }

    /// 按存档恢复；超过容量和时限的部分截掉。
    pub fn restore(units: u64, left_millis: u64) -> Self {
        Self {
            units: units.min(Self::CAPACITY),
            left: left_millis.min(BOTTLE_LIMIT_MILLIS),
        }
    }

    /// 从磁阱分装。空瓶才开始计时，补装不重置时限。
    pub fn fill(&mut self, trap: &mut Trap) {
        let got = trap.take(Self::CAPACITY - self.units);
        if self.units == 0 && got > 0 {
            self.left = BOTTLE_LIMIT_MILLIS;
        }
        self.units += got;
    }

    /// 倒进磁阱，装不下的留在瓶里。
    pub fn pour(&mut self, trap: &mut Trap) {
        self.units = trap.put(self.units);
    }

    /// 在路上走 `millis` 毫秒，超时返回排空掉的份数。
    pub fn advance(&mut self, millis: u64) -> u64 {
        if self.units == 0 {
            return 0;
        }
        self.left = self.left.saturating_sub(millis);
        if self.left > 0 {
            return 0;
        }
        std::mem::take(&mut self.units)
    }
}
