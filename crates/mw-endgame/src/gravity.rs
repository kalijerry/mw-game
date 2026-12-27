//! 引力压机：锚桩成对拉住约束场，场压随时间升到所选等级，断场太久就失稳停机。
//!
//! 规则只用整数毫秒游戏时间，不读时钟、不随机：
//!
//! - 约束强度由四周锚桩成对给出（见 [`strength`]），旁边每多一台压机减一；强度不到所选等级的要求就不开工；
//! - 压缩分 [`STAGES`] 段，功率逐段升到峰值。段内拿足电、强度够才走进度，否则进度停住、应变累积；
//! - 应变满 [`STRAIN_MS`]（装了场缓冲器是 [`STRAIN_BUFFERED_MS`]）就失稳：料全数退回，约束环多磨损，
//!   泄压 [`VENT_MS`] 后再试；连着失稳 [`COLLAPSE_LIMIT`] 次停下等人复位，机器和料都不毁；
//! - 约束环装进机器里用，高等级的环能压低等级的料，用满寿命才换下一个。

/// 一次压缩分成的段数。
pub const STAGES: u8 = 10;
/// 没有场缓冲器时能扛住的断场时长。
pub const STRAIN_MS: u64 = 3_000;
/// 装了场缓冲器时能扛住的断场时长。
pub const STRAIN_BUFFERED_MS: u64 = 30_000;
/// 失稳后的泄压时长。
pub const VENT_MS: u64 = 30_000;
/// 连着失稳这么多次就停下等人复位。
pub const COLLAPSE_LIMIT: u8 = 3;
/// 一个约束环的寿命，按压成一批扣一点算。
pub const RING_LIFE: u8 = 8;
/// 失稳一次扣的寿命。
pub const COLLAPSE_WEAR: u8 = 4;
/// 锚桩离压机的格数。
pub const ANCHOR_REACH: i32 = 2;
/// 四对锚桩，每对关于压机对称。
pub const ANCHOR_PAIRS: [[[i32; 3]; 2]; 4] = [
    [[ANCHOR_REACH, 0, 0], [-ANCHOR_REACH, 0, 0]],
    [[0, 0, ANCHOR_REACH], [0, 0, -ANCHOR_REACH]],
    [
        [ANCHOR_REACH, 0, ANCHOR_REACH],
        [-ANCHOR_REACH, 0, -ANCHOR_REACH],
    ],
    [
        [ANCHOR_REACH, 0, -ANCHOR_REACH],
        [-ANCHOR_REACH, 0, ANCHOR_REACH],
    ],
];
/// 两台压机在三个方向上都近于这么多格时互相拉扯。
pub const INTERFERENCE_REACH: u64 = 8;

/// 简并料等级。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Grade {
    /// 一级：简并料。
    #[default]
    One,
    /// 二级：致密简并料。
    Two,
    /// 三级：临界简并料。
    Three,
}

impl Grade {
    /// 从低到高。
    pub const ALL: [Grade; 3] = [Grade::One, Grade::Two, Grade::Three];

    /// 等级号，1 到 3。
    pub fn number(self) -> u8 {
        self as u8 + 1
    }

    /// 按等级号取，超出范围时没有。
    pub fn from_number(n: u8) -> Option<Self> {
        Self::ALL.get(usize::from(n.checked_sub(1)?)).copied()
    }

    /// 要多大的约束强度。
    pub fn strength(self) -> u8 {
        [1, 3, 4][self as usize]
    }

    /// 每段多久。
    pub fn stage_ms(self) -> u64 {
        [3_000, 6_000, 12_000][self as usize]
    }

    /// 最后一段的功率，每秒单位。
    pub fn peak_power(self) -> u64 {
        [600, 1_200, 2_000][self as usize]
    }
}

/// 四对锚桩给出的约束强度。每格写锚桩的力（没有是 0），一对里取弱的那根，再减去旁边的压机数。
pub fn strength(pairs: [[u8; 2]; 4], neighbours: u32) -> u8 {
    let total: u8 = pairs.iter().map(|[a, b]| a.min(b)).sum();
    total.saturating_sub(u8::try_from(neighbours).unwrap_or(u8::MAX))
}

/// 两台压机近不近：三个方向都在 [`INTERFERENCE_REACH`] 以内。
pub fn interferes(a: [i64; 3], b: [i64; 3]) -> bool {
    a != b && (0..3).all(|i| a[i].abs_diff(b[i]) <= INTERFERENCE_REACH)
}

/// 压机此刻在做什么。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    /// 空着，等料、等场或等电。
    #[default]
    Idle,
    /// 正在压：等级、已走完的段数、本段毫秒数。
    Pressing {
        /// 开工时锁定的等级。
        grade: Grade,
        /// 走完的段数，`0..STAGES`。
        stage: u8,
        /// 本段已走的毫秒数。
        at_ms: u64,
    },
    /// 失稳后泄压，还剩多少毫秒。
    Venting {
        /// 剩余毫秒。
        left_ms: u64,
    },
    /// 连着失稳太多次，等人复位。
    Halted,
}

/// 推进后发生的事，由调用方收放货物。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// 压成一批。
    Made(Grade),
    /// 失稳，料全数退回。
    Collapsed(Grade),
}

/// 装在机器里的约束环。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ring {
    /// 环的等级，能压不高于它的料。
    pub grade: Grade,
    /// 剩余寿命。
    pub life: u8,
}

/// 外部条件，每次推进时由调用方现读。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Field {
    /// 约束强度，见 [`strength`]。
    pub strength: u8,
    /// 有没有场缓冲器。
    pub buffered: bool,
    /// 这段时间拿没拿足 [`Press::demand`] 的电。
    pub powered: bool,
}

/// 一台引力压机，字段就是存档内容。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Press {
    /// 下一批压哪一级，窗口里选。
    pub grade: Grade,
    /// 当前阶段。
    pub phase: Phase,
    /// 装着的约束环。
    pub ring: Option<Ring>,
    /// 累积的断场毫秒数。
    pub strain_ms: u64,
    /// 连着失稳的次数，压成一批清零。
    pub collapses: u8,
    /// 压成的批数。
    pub made: u64,
}

impl Press {
    /// 装着的环能不能压所选等级。
    pub fn ring_fits(&self) -> bool {
        self.ring.is_some_and(|r| r.grade >= self.grade)
    }

    /// 现在能不能装环：空着，且没有合用的环。
    pub fn wants_ring(&self) -> bool {
        self.phase == Phase::Idle && !self.ring_fits()
    }

    /// 装一个新环，换下的旧环作废。
    pub fn fit_ring(&mut self, grade: Grade) {
        self.ring = Some(Ring {
            grade,
            life: RING_LIFE,
        });
    }

    /// 料备齐后开压。调用方先扣料；开不了时返回假，别扣。
    pub fn start(&mut self, strength: u8) -> bool {
        if self.phase != Phase::Idle || !self.ring_fits() || strength < self.grade.strength() {
            return false;
        }
        self.strain_ms = 0;
        self.phase = Phase::Pressing {
            grade: self.grade,
            stage: 0,
            at_ms: 0,
        };
        true
    }

    /// 停机后复位。
    pub fn reset(&mut self) -> bool {
        if self.phase != Phase::Halted {
            return false;
        }
        self.phase = Phase::Idle;
        self.collapses = 0;
        true
    }

    /// 在压时要多少电，每秒单位；逐段升到峰值。
    pub fn demand(&self) -> u64 {
        match self.phase {
            Phase::Pressing { grade, stage, .. } => {
                grade.peak_power() * (u64::from(stage) + 1) / u64::from(STAGES)
            }
            _ => 0,
        }
    }

    /// 能扛住多久断场。
    pub fn strain_limit(buffered: bool) -> u64 {
        if buffered {
            STRAIN_BUFFERED_MS
        } else {
            STRAIN_MS
        }
    }

    /// 照现在的条件，多少毫秒后状态会变（换段、压成、失稳或泄压结束）。没有就是空。
    pub fn next_change_ms(&self, field: Field) -> Option<u64> {
        match self.phase {
            Phase::Pressing { grade, at_ms, .. } => Some(if self.held(field, grade) {
                grade.stage_ms().saturating_sub(at_ms).max(1)
            } else {
                Self::strain_limit(field.buffered)
                    .saturating_sub(self.strain_ms)
                    .max(1)
            }),
            Phase::Venting { left_ms } => Some(left_ms.max(1)),
            Phase::Idle | Phase::Halted => None,
        }
    }

    fn held(&self, field: Field, grade: Grade) -> bool {
        field.powered && field.strength >= grade.strength()
    }

    /// 推进 `dt_ms` 毫秒。功率随段变化，所以换段、压成和失稳时就停下，返回没走完的毫秒数和发生的事。
    pub fn advance(&mut self, dt_ms: u64, field: Field) -> (u64, Option<Outcome>) {
        let Some(change) = self.next_change_ms(field) else {
            return (0, None);
        };
        let step = dt_ms.min(change);
        let left = dt_ms - step;
        let done = step == change;
        match self.phase {
            Phase::Pressing {
                grade,
                stage,
                at_ms,
            } if self.held(field, grade) => {
                self.strain_ms = self.strain_ms.saturating_sub(step);
                if !done {
                    self.phase = Phase::Pressing {
                        grade,
                        stage,
                        at_ms: at_ms + step,
                    };
                } else if stage + 1 < STAGES {
                    self.phase = Phase::Pressing {
                        grade,
                        stage: stage + 1,
                        at_ms: 0,
                    };
                } else {
                    self.phase = Phase::Idle;
                    self.strain_ms = 0;
                    self.collapses = 0;
                    self.made += 1;
                    self.wear(1);
                    return (left, Some(Outcome::Made(grade)));
                }
            }
            Phase::Pressing { grade, .. } => {
                self.strain_ms += step;
                if done {
                    self.strain_ms = 0;
                    self.collapses += 1;
                    self.wear(COLLAPSE_WEAR);
                    self.phase = if self.collapses >= COLLAPSE_LIMIT {
                        Phase::Halted
                    } else {
                        Phase::Venting { left_ms: VENT_MS }
                    };
                    return (left, Some(Outcome::Collapsed(grade)));
                }
            }
            Phase::Venting { left_ms } => {
                self.phase = if done {
                    Phase::Idle
                } else {
                    Phase::Venting {
                        left_ms: left_ms - step,
                    }
                };
            }
            Phase::Idle | Phase::Halted => {}
        }
        (left, None)
    }

    fn wear(&mut self, points: u8) {
        self.ring = self.ring.and_then(|r| {
            let life = r.life.saturating_sub(points);
            (life > 0).then_some(Ring { life, ..r })
        });
    }

    /// 核对读档内容是否合法。
    pub fn check(&self) -> Result<(), String> {
        let stage_ok = match self.phase {
            Phase::Pressing {
                grade,
                stage,
                at_ms,
            } => stage < STAGES && at_ms < grade.stage_ms(),
            Phase::Venting { left_ms } => (1..=VENT_MS).contains(&left_ms),
            Phase::Idle | Phase::Halted => true,
        };
        let ring_ok = self.ring.is_none_or(|r| (1..=RING_LIFE).contains(&r.life));
        if stage_ok && ring_ok && self.collapses <= COLLAPSE_LIMIT {
            Ok(())
        } else {
            Err("引力压机的进度或约束环寿命越界".into())
        }
    }
}
