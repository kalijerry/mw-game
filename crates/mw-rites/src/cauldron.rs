//! 熬釜修饰类型与容量计算。

use crate::RiteError;
/// 可加入熬釜的基料或修饰类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mod {
    /// 基料，占 2 点。
    Base,
    /// 延时，占 1 点。
    Delay,
    /// 增强，占 2 点。
    Boost,
    /// 扩散，占 2 点。
    Spread,
    /// 浓缩：一锅出两瓶。
    Concentrate,
}
/// 返回指定项占用的熬釜点数（延时 1 点，其余 2 点）。
pub fn mod_cost(m: Mod) -> u32 {
    if m == Mod::Delay {
        1
    } else {
        2
    }
}
/// 在已占用点数 `used` 上加入 `m`，超出 6 点容量上限则返回 [`RiteError::NoCapacity`]。
pub fn add_mod(used: u32, m: Mod) -> Result<u32, RiteError> {
    used.checked_add(mod_cost(m))
        .filter(|&n| n <= 6)
        .ok_or(RiteError::NoCapacity)
}
