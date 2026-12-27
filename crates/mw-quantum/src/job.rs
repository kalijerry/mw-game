//! 四类题和一道题要算多久。

use crate::rig::{Block, Machine, Rig};

/// 一道题用掉几盘题带。
pub const TAPES_PER_JOB: u32 = 1;
const MILLION: u64 = 1_000_000;
/// 重算这么多还嫌少的题直接不开工，百万分比。
const HOPELESS: u64 = 900_000;
/// 专用机比通用机理想耗时慢几倍。
const SPECIAL_SLOWER: u64 = 3;
/// 专用机最多用几片芯片。
const SPECIAL_CHIPS: u64 = 4;

/// 题目种类。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Task {
    /// 材料配比：短而宽，一次比很多种，出配比卡。
    #[default]
    Ratio,
    /// 运输路线：给物料胶囊排航线。
    Route,
    /// 全厂排产：又宽又长。
    Schedule,
    /// 研究课题：窄而深，给工业研究交算力点。
    Topic,
}

impl Task {
    /// 全部。
    pub const ALL: [Self; 4] = [Self::Ratio, Self::Route, Self::Schedule, Self::Topic];

    /// 要几个逻辑位才能一次算完；不够就拆成几段。
    pub const fn width(self) -> u64 {
        match self {
            Self::Ratio => 20,
            Self::Route => 8,
            Self::Schedule => 12,
            Self::Topic => 4,
        }
    }

    /// 有多少步；步数越多越怕出错。
    pub const fn depth(self) -> u64 {
        match self {
            Self::Ratio => 20,
            Self::Route => 60,
            Self::Schedule => 150,
            Self::Topic => 300,
        }
    }

    /// 一点不出错、一次放得下时要几秒。
    pub const fn secs(self) -> u64 {
        match self {
            Self::Ratio => 120,
            Self::Route => 300,
            Self::Schedule => 480,
            Self::Topic => 360,
        }
    }
}

/// 纠错距离。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Distance {
    /// 距离 3：省物理位，适合短题。
    #[default]
    Three,
    /// 距离 5。
    Five,
    /// 距离 7：最可靠，最占物理位。
    Seven,
}

impl Distance {
    /// 全部，从小到大。
    pub const ALL: [Self; 3] = [Self::Three, Self::Five, Self::Seven];

    /// 数值。
    pub const fn value(self) -> u64 {
        [3, 5, 7][self as usize]
    }

    /// 一个逻辑位占几个物理位。
    pub const fn physical(self) -> u64 {
        2 * self.value() * self.value()
    }

    /// 物理位每步出错率是 `error` 时，逻辑位每步的出错率；都是百万分比。
    ///
    /// 物理出错率低于百分之一时距离越大越好，高于它反而越纠越错。
    pub fn logical_error(self, error: u64) -> u64 {
        let mut out = MILLION / 10;
        for _ in 0..self.value().div_ceil(2) {
            out = (out * error).div_ceil(10_000).min(MILLION);
        }
        out
    }
}

/// 一道题的打算。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    /// 要几秒。
    pub secs: u64,
    /// 有几个逻辑位；专用机为 0。
    pub logical: u64,
    /// 拆成几段。
    pub pieces: u64,
    /// 平均要算几遍，千分比。
    pub tries: u64,
}

/// `rig` 现在算 `task` 要多久；开不了工时说明原因。不看电和题带。
pub fn plan(rig: &Rig, task: Task, distance: Distance) -> Result<Plan, Block> {
    if rig.machine == Machine::Special {
        return special(rig, task);
    }
    let state = rig.state()?;
    let logical = state.physical / distance.physical();
    if logical == 0 {
        return Err(Block::TooFew);
    }
    let fail = task.depth() * distance.logical_error(state.error);
    if fail >= HOPELESS {
        return Err(Block::TooLong);
    }
    let pieces = task.width().div_ceil(logical);
    let tries = (MILLION * 1_000).div_ceil(MILLION - fail);
    Ok(Plan {
        secs: (task.secs() * pieces * tries).div_ceil(1_000),
        logical,
        pieces,
        tries,
    })
}

fn special(rig: &Rig, task: Task) -> Result<Plan, Block> {
    rig.built()?;
    if task == Task::Topic {
        return Err(Block::Unsuited);
    }
    let chips = rig.odds.min(SPECIAL_CHIPS);
    if chips == 0 {
        return Err(Block::Chips);
    }
    let tries = 1_000 * (4 + rig.noise()) / 4;
    // 装满四片才到三倍，少一片就更慢；冷却水不足同样按比例放慢。
    let work = task.secs() * SPECIAL_SLOWER * SPECIAL_CHIPS * tries;
    Ok(Plan {
        secs: work.div_ceil(chips * rig.cold.min(1_000)),
        logical: 0,
        pieces: 1,
        tries,
    })
}
