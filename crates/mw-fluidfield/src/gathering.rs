//! 油田地面集输：集油站、注水站和管线泵站摆在哪，决定一口井能拿到多少。
//!
//! 只看水平方向的管线长度（两点横纵距离之和），坐标是世界格子坐标。
//! - 井到集油站不超过 [`SPAN`] 格直接接上；更远要靠泵站一段接一段地送，每段不超过 [`SPAN`]。
//! - 没接上集油站的井靠罐车零散拉油，只拿到 [`LOOSE_PERCENT`]。
//! - 注水要有注水站在 [`NEAREST`] 到 [`SPAN_INJECTION`] 格之间：太近水直接窜进油井，太远压不过来，
//!   两种情况都只拿到 [`DRY_PERCENT`]。
//!
//! 结果只由井位和站位决定，与摆放先后、推进步长无关。

/// 一段管线的最大长度，格。
pub const SPAN: u64 = 32;
/// 注水站离井的最近距离，格。
pub const NEAREST: u64 = 16;
/// 注水站离井的最远距离，格。
pub const SPAN_INJECTION: u64 = 64;
/// 没接上集油站时的产量百分数。
pub const LOOSE_PERCENT: u32 = 60;
/// 注水没有合适注水站时的产量百分数。
pub const DRY_PERCENT: u32 = 50;

/// 地面集输设备的种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Station {
    /// 集油站：井液的终点。
    Gathering,
    /// 管线泵站：把管线接长一段。
    Pump,
    /// 注水站：给周围的井补压。
    Injection,
}

/// 水平格子坐标 `(x, z)`。
pub type Spot = (i64, i64);

/// 两点间的管线长度。
pub fn pipe(a: Spot, b: Spot) -> u64 {
    a.0.abs_diff(b.0).saturating_add(a.1.abs_diff(b.1))
}

/// 从 `start` 出发，经泵站能否接到某个集油站。
pub fn gathered(start: Spot, stations: &[(Spot, Station)]) -> bool {
    let of = |kind| stations.iter().filter(move |s| s.1 == kind).map(|s| s.0);
    let mut pumps: Vec<Spot> = of(Station::Pump).collect();
    let mut frontier = vec![start];
    while let Some(at) = frontier.pop() {
        if of(Station::Gathering).any(|g| pipe(at, g) <= SPAN) {
            return true;
        }
        pumps.retain(|&p| {
            let near = pipe(at, p) <= SPAN;
            if near {
                frontier.push(p);
            }
            !near
        });
    }
    false
}

/// 井离注水站的情况。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Injection {
    /// 有注水站在合适的距离上。
    Good,
    /// 有注水站贴得太近，发生水窜。
    Breakthrough,
    /// 够得着的范围里没有注水站。
    Absent,
}

/// 判断 `well` 的注水条件。只要有一座贴得太近就水窜。
pub fn injection(well: Spot, stations: &[(Spot, Station)]) -> Injection {
    let mut found = Injection::Absent;
    for &(spot, kind) in stations {
        let length = pipe(well, spot);
        if kind != Station::Injection {
            continue;
        }
        if length < NEAREST {
            return Injection::Breakthrough;
        }
        if length <= SPAN_INJECTION {
            found = Injection::Good;
        }
    }
    found
}

/// 一口井被打折的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// 油田上还没有集油站。
    NoStation,
    /// 有集油站，但超过 [`SPAN`] 格且泵站没接上。
    TooFar,
    /// 注水站贴得太近。
    TooClose,
    /// 注水范围里没有注水站。
    NoInjector,
}

impl Fault {
    /// 固定的文字标识，用在窗口内容和语言条目里。
    pub const fn id(self) -> &'static str {
        match self {
            Self::NoStation => "no_station",
            Self::TooFar => "too_far",
            Self::TooClose => "too_close",
            Self::NoInjector => "no_injector",
        }
    }
}

/// `well` 现在的全部毛病。`water` 表示这口井在用注水开采。
pub fn faults(well: Spot, water: bool, stations: &[(Spot, Station)]) -> Vec<Fault> {
    let mut out = Vec::new();
    if !gathered(well, stations) {
        let any = stations.iter().any(|s| s.1 == Station::Gathering);
        out.push(if any { Fault::TooFar } else { Fault::NoStation });
    }
    if water {
        match injection(well, stations) {
            Injection::Good => {}
            Injection::Breakthrough => out.push(Fault::TooClose),
            Injection::Absent => out.push(Fault::NoInjector),
        }
    }
    out
}

/// 一口井实际拿到的百分数。
pub fn percent(base: u32, well: Spot, water: bool, stations: &[(Spot, Station)]) -> u32 {
    faults(well, water, stations)
        .iter()
        .fold(base, |out, fault| {
            let keep = match fault {
                Fault::NoStation | Fault::TooFar => LOOSE_PERCENT,
                Fault::TooClose | Fault::NoInjector => DRY_PERCENT,
            };
            out * keep / 100
        })
}

#[cfg(test)]
mod tests {
    use super::Station::{Gathering, Injection as Water, Pump};
    use super::*;

    #[test]
    fn a_far_well_needs_a_chain_of_pumps() {
        let mut layout = vec![((90, 0), Gathering)];
        assert!(!gathered((0, 0), &layout));
        layout.push(((30, 0), Pump));
        assert!(!gathered((0, 0), &layout));
        layout.push(((60, 0), Pump));
        assert!(gathered((0, 0), &layout));
        // 泵站摆到管线外面就接不上。
        layout[1] = ((30, 40), Pump);
        assert!(!gathered((0, 0), &layout));
    }

    #[test]
    fn water_wants_the_injector_neither_close_nor_far() {
        let at = |x| [((x, 0), Water)];
        assert_eq!(injection((0, 0), &at(8)), Injection::Breakthrough);
        assert_eq!(injection((0, 0), &at(40)), Injection::Good);
        assert_eq!(injection((0, 0), &at(65)), Injection::Absent);
    }

    #[test]
    fn a_planned_field_beats_a_loose_one() {
        let planned = [((0, 20), Gathering), ((24, 0), Water)];
        assert_eq!(percent(100, (0, 0), true, &planned), 100);
        assert_eq!(percent(100, (0, 0), true, &[]), 30);
        assert_eq!(percent(100, (0, 0), false, &[]), 60);
        assert_eq!(percent(100, (i64::MAX, i64::MIN), false, &planned), 60);
    }
}
