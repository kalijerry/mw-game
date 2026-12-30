//! 制氢—燃料电池往返储能效率计算。
use crate::{bounded, Mu};
/// 氢能往返链路的效率参数（千分比）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HydrogenChain {
    /// 电解槽效率（千分比，计算时截断至 1000）。
    pub electrolyzer_permille: u64,
    /// 燃料电池效率（千分比，计算时截断至 1000）。
    pub cell_permille: u64,
}
/// 默认氢能往返参数（电解 800‰，燃料电池 500‰）。
pub const CHAIN: HydrogenChain = HydrogenChain {
    electrolyzer_permille: 800,
    cell_permille: 500,
};
fn product(c: &HydrogenChain) -> u64 {
    c.electrolyzer_permille.min(1000) * c.cell_permille.min(1000)
}
/// 返回往返总效率（千分比，向下取整）。
pub fn round_trip_permille(c: &HydrogenChain) -> u64 {
    product(c) / 1000
}
/// 返回投入 `in_mu` 毫单位电能后可回收的毫单位电能。
pub fn hydrogen_energy_back(in_mu: Mu, c: &HydrogenChain) -> Mu {
    bounded(u128::from(in_mu) * u128::from(product(c)) / 1_000_000)
}
