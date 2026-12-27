//! 成品按半衰期衰减。只用整数：整半衰期减半，半衰期之内按直线插值。

use crate::Product;

/// 低于这个强度就算过期。
const EXPIRED_BELOW: u32 = 250;

/// 放了 `age_ms` 之后还剩多少强度，千分比。
pub const fn strength(product: Product, age_ms: u64) -> u32 {
    let half = product.half_life_ms();
    let halves = age_ms / half;
    if halves >= 10 {
        return 0;
    }
    let top = 1000u64 >> halves;
    let within = age_ms % half;
    (top - (top / 2) * within / half) as u32
}

/// 过期的源和示踪剂只能回收做靶件。
pub fn expired(product: Product, age_ms: u64) -> bool {
    strength(product, age_ms) < EXPIRED_BELOW
}
