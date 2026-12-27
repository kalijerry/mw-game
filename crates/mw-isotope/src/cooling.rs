//! 水池冷却和热室分离。冷却时间决定要多厚的屏蔽。

use crate::Target;

/// 冷却满这么久，最薄的屏蔽就够。
const FULL_MS: u64 = 480_000;
/// 屏蔽每差一级，产量扣这么多千分比。
const SHORT_LOSS: u32 = 250;

/// 一件靶件冷却后的处理结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cooling {
    /// 热室需要的屏蔽级数，1 到 4。
    pub shield_needed: u8,
    /// 分离出的成品，千分比。
    pub product_permille: u32,
}

/// 靶件在水池里待了 `cooled_ms` 后，用 `shield` 级屏蔽的热室分离。
///
/// 短寿命产物在池子里同样在衰减，所以不是冷得越久越好。
pub const fn cooling(target: Target, cooled_ms: u64, shield: u8) -> Cooling {
    let step = FULL_MS / 3;
    let waited = if cooled_ms / step > 3 {
        3
    } else {
        (cooled_ms / step) as u8
    };
    let shield_needed = 4 - waited;
    let short = shield_needed.saturating_sub(shield) as u32;
    let kept = 1000u32.saturating_sub(short * SHORT_LOSS);
    let clean = 1000u32.saturating_sub(target.impurity_permille);
    let left = crate::strength(target.product, cooled_ms);
    let product_permille = (target.yield_permille as u64 * kept as u64 * clean as u64 / 1_000_000
        * left as u64
        / 1000) as u32;
    Cooling {
        shield_needed,
        product_permille,
    }
}
