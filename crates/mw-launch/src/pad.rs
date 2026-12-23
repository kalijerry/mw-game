//! 一座发射台：转运、加注、倒计时、升空。

use crate::{Model, Stock, TICK_MS};

/// 台边的储罐放多少罐推进剂（暂定）。
pub const TANK: u64 = 256;
/// 加注一罐多久，毫秒（暂定）。
pub const CAN_MS: u64 = 400;
/// 倒计时多久，毫秒（暂定）。
pub const COUNT_MS: u64 = 10_000;
/// 从离台到看不见多久，毫秒（暂定）。这段时间台子空不出来。
pub const CLIMB_MS: u64 = 40_000;
/// 助推级从看得见到落上台多久，毫秒（暂定）。
pub const LAND_MS: u64 = 25_000;

/// 发射台在做什么。`kind` 是火箭在型号表里的序号，`left` 是还剩多少刻。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    /// 台上没有火箭。
    #[default]
    Empty,
    /// 转运车载着火箭往台子开。
    Roll {
        /// 型号。
        kind: u8,
        /// 剩下的刻数。
        left: u64,
    },
    /// 立在台上加注。
    Fuel {
        /// 型号。
        kind: u8,
        /// 已经加进火箭的罐数。
        cans: u64,
        /// 这一罐加了多少刻。
        work: u64,
    },
    /// 加满了，倒计时；没放行时停在满数。
    Count {
        /// 型号。
        kind: u8,
        /// 剩下的刻数。
        left: u64,
    },
    /// 点火升空，火箭已经不归台子管，只占着地方。
    Climb {
        /// 型号。
        kind: u8,
        /// 剩下的刻数。
        left: u64,
    },
}

/// 一座发射台的全部状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Pad {
    /// 转运车从坞开到台上要多少刻；没有转运坞为 `None`。
    pub road: Option<u64>,
    /// 塔架、控制台和电都齐。
    pub ready: bool,
    /// 不自动发射，加满了等人按。
    pub hold: bool,
    /// 人按了发射：放行台上这一枚。
    pub go: bool,
    pub phase: Phase,
    /// 转运车空车回坞还要多少刻。
    pub back: u64,
    /// 储罐里的推进剂。
    pub tank: u64,
    /// 回来的东西，等人取。
    pub bay: Stock,
}

impl Pad {
    /// 台子空着、转运车在坞里、回收区清空了、配套齐，可以出下一枚。
    pub fn clear(&self) -> bool {
        let idle = self.phase == Phase::Empty && self.back == 0 && self.bay.is_empty();
        idle && self.ready && self.road.is_some()
    }

    /// 推进一刻。点火的那一刻返回型号。
    pub fn tick(&mut self, models: &[Model]) -> Option<u8> {
        self.back = self.back.saturating_sub(1);
        match self.phase {
            Phase::Empty => {}
            // 路变短了就按新的路走。
            Phase::Roll { kind, left } => {
                if let Some(road) = self.road {
                    let left = left.min(road);
                    self.phase = if left > 1 {
                        Phase::Roll {
                            kind,
                            left: left - 1,
                        }
                    } else {
                        self.back = road;
                        Phase::Fuel {
                            kind,
                            cans: 0,
                            work: 0,
                        }
                    };
                }
            }
            Phase::Fuel { kind, cans, work } if self.ready => {
                let need = models.get(usize::from(kind)).map_or(0, |m| m.cans);
                if cans >= need {
                    self.phase = Phase::Count {
                        kind,
                        left: COUNT_MS / TICK_MS,
                    };
                } else if self.tank > 0 {
                    // 一罐加满才从储罐里扣，中途停下不会少。
                    let work = work + 1;
                    let full = work * TICK_MS >= CAN_MS;
                    self.tank -= u64::from(full);
                    self.phase = Phase::Fuel {
                        kind,
                        cans: cans + u64::from(full),
                        work: if full { 0 } else { work },
                    };
                }
            }
            Phase::Count { kind, left } => {
                if !self.ready || (self.hold && !self.go) {
                    // 停下就从头数。
                    self.phase = Phase::Count {
                        kind,
                        left: COUNT_MS / TICK_MS,
                    };
                } else if left > 1 {
                    self.phase = Phase::Count {
                        kind,
                        left: left - 1,
                    };
                } else {
                    self.go = false;
                    self.phase = Phase::Climb {
                        kind,
                        left: CLIMB_MS / TICK_MS,
                    };
                    return Some(kind);
                }
            }
            Phase::Climb { kind, left } => {
                self.phase = if left > 1 {
                    Phase::Climb {
                        kind,
                        left: left - 1,
                    }
                } else {
                    Phase::Empty
                };
            }
            Phase::Fuel { .. } => {}
        }
        None
    }

    /// 没点火的那一枚，和已经加进它肚子里的罐数。
    pub fn grounded(&self, models: &[Model]) -> Option<(u8, u64)> {
        match self.phase {
            Phase::Roll { kind, .. } => Some((kind, 0)),
            Phase::Fuel { kind, cans, .. } => Some((kind, cans)),
            Phase::Count { kind, .. } => {
                Some((kind, models.get(usize::from(kind)).map_or(0, |m| m.cans)))
            }
            Phase::Empty | Phase::Climb { .. } => None,
        }
    }
}
