//! 单条门链路的接收模式、规则、双端账面与状态类型。

/// 被叫端的接收模式开关。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Accept {
    /// 是否允许人员通过。
    pub people: bool,
    /// 是否接收货物。
    pub cargo: bool,
}
impl Default for Accept {
    fn default() -> Self {
        Self {
            people: true,
            cargo: true,
        }
    }
}

/// 门链路的拨号、能耗与批量传输规则。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    /// 拨号到开启所需的游戏毫秒数。
    pub dial_ms: u64,
    /// 拨号基础能耗。
    pub base_cost: u64,
    /// 每个航段附加的拨号能耗。
    pub per_segment: u64,
    /// 开启后每秒预留的维持能耗。
    pub upkeep: u64,
    /// 每秒锁定的最大货物批量。
    pub batch: u64,
}
impl Default for Rules {
    fn default() -> Self {
        Self {
            dial_ms: 5000,
            base_cost: 2000,
            per_segment: 1000,
            upkeep: 10,
            batch: 20,
        }
    }
}

/// 在途数专属于这条链路；接收空间是本次可放入的剩余数量。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ends {
    /// 发出侧可用存货。
    pub sender_stock: u64,
    /// 本链路当前已锁定在途的货物数量。
    pub in_transit: u64,
    /// 接收侧已有存货。
    pub receiver_stock: u64,
    /// 接收侧本次可放入的剩余空间。
    pub receiver_free: u64,
}

impl Ends {
    pub(super) fn free(&self) -> u64 {
        self.receiver_free.min(u64::MAX - self.receiver_stock)
    }
    pub(super) fn receive(&mut self, n: u64) {
        self.receiver_stock += n;
        self.receiver_free -= n;
    }
}

/// 门链路生命周期阶段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkPhase {
    /// 拨号等待开启中。
    Dialing,
    /// 已开启并持续预留维持能耗。
    Open,
    /// 已关闭。
    Closed,
}

/// 拨号或重拨失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialError {
    /// 被叫地址不在地址簿中。
    UnknownAddress,
    /// 主叫侧能量不足以支付拨号能耗。
    NotEnoughEnergy {
        /// 所需拨号能耗。
        need: u64,
        /// 当前可用能量。
        have: u64,
    },
    /// 现有链路尚未关闭，不能重拨。
    Busy,
    /// 拨号能耗或开启时刻发生整数溢出。
    Overflow,
}
