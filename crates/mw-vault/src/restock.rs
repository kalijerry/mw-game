//! 补货接口：目标数量减去实存和仍有效的补货承诺，差额为正才下单。

/// 仍有效的承诺，三项互斥计数：已申请未开工、在制、在途。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Commitments {
    /// 已申请但尚未开工的数量。
    pub requested: u64,
    /// 正在制作中的数量。
    pub in_progress: u64,
    /// 已完工但仍在运输途中的数量。
    pub in_transit: u64,
}

impl Commitments {
    /// 返回三项有效承诺之和。
    pub fn total(&self) -> u64 {
        self.requested + self.in_progress + self.in_transit
    }

    /// 阶段切换：申请变在制。总量不变。
    pub fn start(&mut self, n: u64) {
        let n = n.min(self.requested);
        self.requested -= n;
        self.in_progress += n;
    }

    /// 阶段切换：在制变在途。总量不变。
    pub fn ship(&mut self, n: u64) {
        let n = n.min(self.in_progress);
        self.in_progress -= n;
        self.in_transit += n;
    }

    /// 入库：在途减少。入库的货同时计入实存，由调用方更新。
    pub fn land(&mut self, n: u64) {
        self.in_transit -= n.min(self.in_transit);
    }
}

/// 自动补货策略参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Restock {
    /// 目标维持的库存与承诺总量。
    pub target: u64,
    /// 单次下单上限。
    pub cap: u64,
}

impl Restock {
    /// 本次应下的数量。检测信号本身不下单，只有这里算出的差额才会。
    pub fn order(&self, stock: u64, c: &Commitments) -> u64 {
        self.target.saturating_sub(stock + c.total()).min(self.cap)
    }
}
