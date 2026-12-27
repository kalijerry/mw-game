//! 工艺窗口和数字工艺卡：重点配方有三个可调参数，试产找到窗口后固化成卡。
//!
//! 全部按条件算死，不掷随机数，也不看帧率或线程数。用法：
//! 1. 每条配方有一个 [`Window`]（中心位置），可用 [`Window::of`] 从配方键得出；
//! 2. 按 [`Settings`] 试产一次得到 [`Trial`]：总分，外加偏得最远的那个参数该往哪调；
//! 3. 分数够了用 [`Card::fix`] 固化成卡，卡上只能选一个主方向 [`Goal`]；
//! 4. [`Card::effect`] 给出耗时、能耗和良率读数，良率交给 `mw_yield::grade`。
//!
//! 换产品时按有没有备好卡决定换型时间，见 [`Library::changeover_ms`]。
//! 本包不认识配方表、机器和物品。
//!
//! 卡经数据线下发：[`connected`] 算出从工艺库接通到哪些格。

use std::collections::BTreeMap;

mod link;
pub use link::connected;

use mw_yield::{Factor, Reading, Scale};

/// 每个参数的刻度是 0 到这个数。
pub const DIAL_MAX: u8 = 20;
/// 低于这个分数的试产固化不了工艺卡。
pub const CARD_SCORE: u32 = 50;

/// 按工艺分数分级的良率表：90 起满产，70 起八分之七，50 起四分之三。
pub const WINDOW_SCALE: Scale = Scale {
    factor: Factor::Precision,
    steps: &[(90, 1000), (70, 875), (50, 750)],
};

/// 声明了窗口的配方在没有工艺卡时的良率读数：出八分之七。
pub const UNTUNED: Reading = Reading {
    scale: &WINDOW_SCALE,
    value: 70,
};

/// 三个可调参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Temperature,
    Takt,
    Feed,
}

/// 三个参数的顺序，[`Settings`] 和 [`Window`] 里的下标照它排。
pub const AXES: [Axis; 3] = [Axis::Temperature, Axis::Takt, Axis::Feed];

/// 一组设定值；超过刻度上限按上限算。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings(pub [u8; 3]);

/// 一条配方的窗口中心。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window(pub [u8; 3]);

/// 量测给出的调整方向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hint {
    Raise(Axis),
    Lower(Axis),
}

/// 一次试产的量测结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trial {
    /// 0 到 100，100 是正中。
    pub score: u32,
    /// 偏得最远的参数该往哪调；正中时没有。
    pub hint: Option<Hint>,
}

impl Window {
    /// 由配方键得出窗口中心：同一个键在任何机器和版本上都一样。
    /// 中心避开两端，各参数落在 4 到 16。
    pub fn of(recipe: &str) -> Self {
        // FNV-1a，结果固定，不用带随机种子的标准哈希。
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in recipe.bytes() {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
        Self([0, 1, 2].map(|i| 4 + ((hash >> (i * 16)) % 13) as u8))
    }

    /// 按这组设定试产一次。
    pub fn trial(&self, settings: Settings) -> Trial {
        let mut off = 0;
        let mut worst: Option<(u8, Hint)> = None;
        for (i, axis) in AXES.into_iter().enumerate() {
            let (set, want) = (settings.0[i].min(DIAL_MAX), self.0[i]);
            let gap = set.abs_diff(want);
            off += u32::from(gap);
            if gap > worst.map_or(0, |w| w.0) {
                let hint = match set < want {
                    true => Hint::Raise(axis),
                    false => Hint::Lower(axis),
                };
                worst = Some((gap, hint));
            }
        }
        Trial {
            score: 100u32.saturating_sub(off * 5),
            hint: worst.map(|w| w.1),
        }
    }
}

/// 一张卡只能有一个主方向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    Speed,
    Material,
    Power,
}

/// 固化下来的工艺卡。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Card {
    pub settings: Settings,
    pub goal: Goal,
    pub score: u32,
}

/// 按卡生产时的系数。
#[derive(Clone, Copy, Debug)]
pub struct Effect {
    /// 耗时，原配方是 1000。
    pub time_permille: u32,
    /// 能耗，原配方是 1000。
    pub energy_permille: u32,
    /// 良率读数。
    pub yield_reading: Reading,
}

impl Card {
    /// 把一次够格的试产固化成卡；分数不到 [`CARD_SCORE`] 为 `None`。
    pub fn fix(window: Window, settings: Settings, goal: Goal) -> Option<Self> {
        let score = window.trial(settings).score;
        (score >= CARD_SCORE).then_some(Self {
            settings,
            goal,
            score,
        })
    }

    /// 主方向得大头，代价落在另一项上。
    pub fn effect(&self) -> Effect {
        // 0 到 50：离及格线越远，好处越大。
        let margin = self.score.saturating_sub(CARD_SCORE).min(50);
        let (time_permille, energy_permille, bonus) = match self.goal {
            Goal::Speed => (1000 - margin * 6, 1000 + margin * 2, 0),
            Goal::Power => (1000 + margin * 2, 1000 - margin * 6, 0),
            Goal::Material => (1000 + margin * 2, 1000, 10),
        };
        Effect {
            time_permille,
            energy_permille,
            yield_reading: Reading {
                scale: &WINDOW_SCALE,
                value: (self.score + bonus).min(100),
            },
        }
    }
}

/// 工艺库：每条配方最多一张卡。接得上同一个库的机台共用里面的卡。
#[derive(Clone, Debug, Default)]
pub struct Library {
    cards: BTreeMap<String, Card>,
}

impl Library {
    /// 存卡，返回被顶掉的旧卡。
    pub fn store(&mut self, recipe: &str, card: Card) -> Option<Card> {
        self.cards.insert(recipe.to_owned(), card)
    }

    pub fn card(&self, recipe: &str) -> Option<&Card> {
        self.cards.get(recipe)
    }

    /// 按配方键的字典序列出全部卡，供存档和界面使用。
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Card)> {
        self.cards.iter().map(|(key, card)| (key.as_str(), card))
    }

    /// 换做这条配方要停多久：库里有卡只要四分之一。
    pub fn changeover_ms(&self, recipe: &str, base_ms: u64) -> u64 {
        match self.card(recipe) {
            Some(_) => base_ms / 4,
            None => base_ms,
        }
    }
}
