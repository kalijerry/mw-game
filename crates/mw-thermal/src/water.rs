//! 水轮机按流水格数计算的出力换算。

use crate::Cu;
/// 按每格流水出力与流水格数（上限 9 格）计算总出力，单位厘单位/秒。
pub fn water_output_cu(per_cell_cu: Cu, flowing: u32) -> Cu {
    per_cell_cu.saturating_mul(u64::from(flowing.min(9)))
}
