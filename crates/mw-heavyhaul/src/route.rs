//! 路线检查：按段核对宽度、净空、弯道半径和承重。

use crate::Piece;

/// 走法。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Road,
    Rail,
    Water,
}

/// 一种运载工具。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Carrier {
    pub mode: Mode,
    /// 车板或舱面的长度，格。件不能比它长。
    pub deck_length: u32,
    /// 车板离地高度，格；和件高相加才是通过高度。
    pub deck_height: u32,
    /// 最多装几吨。
    pub capacity: u32,
    /// 车自重，吨；过桥时和货一起算。
    pub tare: u32,
    /// 这辆车自己要的最小转弯半径，格。
    pub turn_radius: u32,
    /// 每分钟走几格（空载和重载一样，超限运输压着速度走）。
    pub blocks_per_min: u32,
}

/// 路线上的一段。`None` 表示这一项没有限制。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Leg {
    pub mode: Mode,
    pub length: u32,
    /// 可通过的宽度。
    pub width: Option<u32>,
    /// 从路面或轨面往上的净空。
    pub clearance: Option<u32>,
    /// 弯道半径；直段为 `None`。
    pub bend: Option<u32>,
    /// 桥面最多承多少吨。
    pub bridge: Option<u32>,
}

/// 卡住的那一项。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    /// 件比车板长。
    TooLong,
    /// 超过车的载重。
    TooHeavy,
    /// 这种车不能走这种路段。
    WrongMode,
    Width,
    Clearance,
    Bend,
    Bridge,
}

/// 为什么过不去。`leg` 是路段序号；车本身装不下时为 `None`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blocked {
    pub leg: Option<usize>,
    pub limit: Limit,
    /// 需要多少。
    pub need: u32,
    /// 实际只有多少。
    pub have: u32,
}

/// 查 `piece` 装在 `carrier` 上能否走完 `legs`，返回第一处过不去的地方。
pub fn check(piece: Piece, carrier: Carrier, legs: &[Leg]) -> Result<(), Blocked> {
    let car = |limit, need, have| Blocked {
        leg: None,
        limit,
        need,
        have,
    };
    if piece.length > carrier.deck_length {
        return Err(car(Limit::TooLong, piece.length, carrier.deck_length));
    }
    if piece.tonnes > carrier.capacity {
        return Err(car(Limit::TooHeavy, piece.tonnes, carrier.capacity));
    }
    // 长件扫过弯道时要的半径不小于车长的两倍。
    let turning = carrier.turn_radius.max(piece.length.saturating_mul(2));
    for (i, leg) in legs.iter().enumerate() {
        let at = |limit, need, have| Blocked {
            leg: Some(i),
            limit,
            need,
            have,
        };
        if leg.mode != carrier.mode {
            return Err(at(Limit::WrongMode, 0, 0));
        }
        if let Some(have) = leg.width.filter(|&w| w < piece.width) {
            return Err(at(Limit::Width, piece.width, have));
        }
        let tall = piece.height.saturating_add(carrier.deck_height);
        if let Some(have) = leg.clearance.filter(|&c| c < tall) {
            return Err(at(Limit::Clearance, tall, have));
        }
        // 水路没有要急转的弯。
        if carrier.mode != Mode::Water {
            if let Some(have) = leg.bend.filter(|&r| r < turning) {
                return Err(at(Limit::Bend, turning, have));
            }
        }
        let gross = piece.tonnes.saturating_add(carrier.tare);
        if let Some(have) = leg.bridge.filter(|&b| b < gross) {
            return Err(at(Limit::Bridge, gross, have));
        }
    }
    Ok(())
}

/// 走完全程要多少秒，向上取整。车速为零时返回 `None`。
pub fn travel_secs(carrier: Carrier, legs: &[Leg]) -> Option<u64> {
    let blocks: u64 = legs.iter().map(|l| u64::from(l.length)).sum();
    (carrier.blocks_per_min > 0).then(|| (blocks * 60).div_ceil(u64::from(carrier.blocks_per_min)))
}
