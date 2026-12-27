//! 挂具电镀线的摆法和行车排程：只看一条直线上各槽的先后，不碰世界、物品和机器。
//!
//! 挂具按工件走向依次过：脱脂、酸洗、水洗、镀槽（或氧化槽）、一到三级漂洗，
//! 阳极氧化最后还要封孔。行车架在槽的上面，每多一槽多走一段；行车走得比镀槽慢，
//! 镀槽就空着等。漂洗按逆流接水，级数越多用水和废水越少。
//!
//! 调用方给出“离镀槽几步处是什么”，[`plan`] 给出这条线的节拍和用水量。
//! 同样的摆法永远得到同样的结果。
#![warn(missing_docs)]

/// 线上的一种配套件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// 脱脂槽。
    Degrease,
    /// 酸洗活化槽。
    Pickle,
    /// 水洗或漂洗槽。
    Rinse,
    /// 封孔槽。
    Seal,
    /// 架在某个槽上面的行车。
    Hoist,
}

/// 摆好的一条线。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Rack {
    /// 行车走完一个来回的时间（毫秒），一批的工时不会比它短。
    pub travel_ms: u64,
    /// 用水量和废水量相对单级漂洗的千分比。
    pub water_permille: u32,
}

impl Rack {
    /// 按用水千分比换算一份水量，向上取整。
    pub fn water(&self, amount: u32) -> u32 {
        (u64::from(amount) * u64::from(self.water_permille)).div_ceil(1000) as u32
    }
}

/// 这条线为什么开不了。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fault {
    /// 镀槽前面缺脱脂、酸洗或水洗，或者顺序不对。
    Pretreatment,
    /// 镀槽后面没有漂洗槽。
    Rinse,
    /// 漂洗后面缺封孔槽。
    Seal,
    /// 没有行车。
    Hoist,
}

/// 行车过一个槽位的时间，毫秒。
pub const STEP_MS: u64 = 1_000;
/// 镀槽前面依次要有的槽，从镀槽往外数。
const BEFORE: [Part; 3] = [Part::Rinse, Part::Pickle, Part::Degrease];
/// 一、二、三级逆流漂洗的用水千分比。
const WATER: [u32; 3] = [1000, 250, 125];
/// 一条线上最多有几台行车起作用。
const MAX_HOISTS: u64 = 2;

/// 核对一条线。`at(step, above)` 是离镀槽 `step` 步处（负数在前道）地面上的槽，
/// `above` 为真时问它上方的行车。`seal` 表示这种镀槽最后要封孔。
pub fn plan(seal: bool, at: impl Fn(i32, bool) -> Option<Part>) -> Result<Rack, Fault> {
    let mut first = 0;
    for part in BEFORE {
        first -= 1;
        if at(first, false) != Some(part) {
            return Err(Fault::Pretreatment);
        }
    }
    let rinses = (1..=WATER.len() as i32)
        .take_while(|&s| at(s, false) == Some(Part::Rinse))
        .count() as i32;
    if rinses == 0 {
        return Err(Fault::Rinse);
    }
    let mut last = rinses;
    if seal {
        last += 1;
        if at(last, false) != Some(Part::Seal) {
            return Err(Fault::Seal);
        }
    }
    let hoists = (first..=last)
        .filter(|&s| at(s, true) == Some(Part::Hoist))
        .count() as u64;
    if hoists == 0 {
        return Err(Fault::Hoist);
    }
    let tanks = u64::from(first.abs_diff(last)) + 1;
    Ok(Rack {
        travel_ms: (2 * tanks * STEP_MS).div_ceil(hoists.min(MAX_HOISTS)),
        water_permille: WATER[rinses as usize - 1],
    })
}
