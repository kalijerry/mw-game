//! 比较元件读取背面（含隔一实心块）容器与状态方块的 0–15 模拟强度计算与站点对接。

use crate::piece::{Gate, Piece};
use crate::site::Site;
use mw_signal::{offset_cell_checked, Cell, MAX_LEVEL};

/// 比较元件可读取的状态方块或容器读数输入。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompareReading {
    /// 空容器或无状态输出。
    Empty,
    /// 普通容器占满度：`weighted_num` 为各格 `count * 64 / max_stack` 之和，`total_slots` 为总格数。
    Container {
        /// 各格折算为 64 件等效量的分子之和。
        weighted_num: u128,
        /// 容器总格数。
        total_slots: usize,
    },
    /// 自动合成器：已填槽位 + 已禁用槽位（0–9）。
    Crafter {
        /// 非空槽位数。
        filled: usize,
        /// 被禁用槽位数。
        disabled: usize,
    },
    /// 唱片机唱片编号（0–15）。
    Disc(u8),
    /// 分级状态方块：炼药锅水位、堆肥桶层数、蜂巢蜜级、重生锚充能、蛋糕余片等。
    Level {
        /// 当前级数。
        value: u8,
        /// 满级值。
        max: u8,
    },
    /// 讲台页码（1..=pages 线性映射为 1–15）。
    Page {
        /// 当前页码（1 起）。
        page: u32,
        /// 总页数。
        pages: u32,
    },
    /// 雕纹书架末次操作槽位（0–6，夹至 0–15）。
    LastSlot(u8),
    /// 展示框旋转档位（0–7 映射为 1–8）。
    Rotation(u8),
    /// 铜傀儡雕像姿势编号（0–15）。
    StatuePose(u8),
    /// 铜灯开关状态（亮为 15，灭为 0）。
    CopperBulb {
        /// 当前是否点亮。
        lit: bool,
    },
    /// 通用原始强度（未单独登记的未来方块可通过此变体接入，自动夹至 0–15）。
    Raw(u8),
}

/// 按 `(当前数量, 堆叠上限)` 计算容器 0–15 比较器强度。
///
/// 全空为 0；只要有物品则至少为 1，并按 `1 + floor(14 * sum(count/max_stack) / total_slots)` 计算。
pub fn container_level(slots: &[(u32, u32)], total_slots: usize) -> u8 {
    if total_slots == 0 || slots.is_empty() {
        return 0;
    }
    let mut non_empty = false;
    let mut weighted_num: u128 = 0;
    for &(count, max_stack) in slots {
        if count == 0 || max_stack == 0 {
            continue;
        }
        non_empty = true;
        let capped = count.min(max_stack);
        weighted_num = weighted_num.saturating_add(u128::from(capped) * 64 / u128::from(max_stack));
    }
    if !non_empty {
        return 0;
    }
    reading_level(CompareReading::Container {
        weighted_num,
        total_slots,
    })
}

/// 计算自动合成器的 0–9 比较器强度（已填槽位 + 已禁用槽位）。
pub fn crafter_level(filled: usize, disabled: usize) -> u8 {
    filled.saturating_add(disabled).min(9) as u8
}

/// 将任意 [`CompareReading`] 换算为 0–15 模拟信号强度。
pub fn reading_level(reading: CompareReading) -> u8 {
    match reading {
        CompareReading::Empty => 0,
        CompareReading::Container {
            weighted_num,
            total_slots,
        } => {
            if weighted_num == 0 || total_slots == 0 {
                return 0;
            }
            let denom = (total_slots as u128).saturating_mul(64);
            let scaled = weighted_num.saturating_mul(14) / denom;
            (1 + scaled.min(14)) as u8
        }
        CompareReading::Crafter { filled, disabled } => crafter_level(filled, disabled),
        CompareReading::Disc(id) => id.min(MAX_LEVEL),
        CompareReading::Level { value, max } => {
            if value == 0 || max == 0 {
                return 0;
            }
            let clamped = value.min(max);
            ((u16::from(clamped) * u16::from(MAX_LEVEL)) / u16::from(max)).min(u16::from(MAX_LEVEL))
                as u8
        }
        CompareReading::Page { page, pages } => {
            if page == 0 || pages == 0 {
                return 0;
            }
            if pages == 1 {
                return 1;
            }
            let p = u128::from(page.min(pages) - 1);
            let denom = u128::from(pages - 1);
            (1 + (p * 14) / denom).min(u128::from(MAX_LEVEL)) as u8
        }
        CompareReading::LastSlot(slot) => slot.min(MAX_LEVEL),
        CompareReading::Rotation(step) => (step % 8) + 1,
        CompareReading::StatuePose(pose) => pose.min(MAX_LEVEL),
        CompareReading::CopperBulb { lit } => {
            if lit {
                MAX_LEVEL
            } else {
                0
            }
        }
        CompareReading::Raw(v) => v.min(MAX_LEVEL),
    }
}

/// 比较元件 `front`（方块正面朝向 0北/1东/2南/3西）对应的背面面序号（`mw_signal::FACES` 下标）。
fn back_face(front: u8) -> usize {
    match front & 3 {
        0 => 5,
        1 => 0,
        2 => 4,
        _ => 1,
    }
}

impl Site {
    /// 刷新全部已登记比较/相减元件从背面（或隔一实心不透明块）读取的 0–15 模拟强度。
    pub fn update_comparators(
        &mut self,
        is_solid_opaque: impl Fn(Cell) -> bool,
        read_analog: impl Fn(Cell) -> Option<u8>,
    ) {
        if self.comparators.is_empty() {
            return;
        }
        let cells: Vec<Cell> = self.comparators.iter().copied().collect();
        for cell in cells {
            let Some(Piece::Gate(Gate::Compare | Gate::Subtract, _, front)) =
                self.shown.get(&cell).map(|s| s.piece)
            else {
                self.comparators.remove(&cell);
                continue;
            };
            // `piece::name.rs` 中元件输出朝向为 `(front + 2) & 3`，故背面输入朝向即为 `front`。
            let face = back_face(front);
            let mut level = 0;
            if let Some(back) = offset_cell_checked(cell, face) {
                if let Some(v) = read_analog(back) {
                    level = v.min(MAX_LEVEL);
                } else if is_solid_opaque(back) {
                    if let Some(back2) = offset_cell_checked(back, face) {
                        if let Some(v) = read_analog(back2) {
                            level = v.min(MAX_LEVEL);
                        }
                    }
                }
            }
            self.circuit.set_back_analog(cell, level);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn container_and_state_formulas_match_expected_levels() {
        assert_eq!(container_level(&[], 27), 0);
        assert_eq!(container_level(&[(1, 64)], 27), 1);
        // 半满箱子（27 格中装 13 组半 = 13*64 + 32）
        let mut half = vec![(64, 64); 13];
        half.push((32, 64));
        assert_eq!(container_level(&half, 27), 8);
        assert_eq!(container_level(&vec![(64, 64); 27], 27), 15);
        assert_eq!(container_level(&vec![(1, 1); 27], 27), 15);

        assert_eq!(crafter_level(0, 0), 0);
        assert_eq!(crafter_level(4, 3), 7);
        assert_eq!(crafter_level(6, 6), 9);

        assert_eq!(
            reading_level(CompareReading::Page { page: 1, pages: 15 }),
            1
        );
        assert_eq!(
            reading_level(CompareReading::Page { page: 8, pages: 15 }),
            8
        );
        assert_eq!(
            reading_level(CompareReading::Page {
                page: 15,
                pages: 15
            }),
            15
        );
        assert_eq!(reading_level(CompareReading::CopperBulb { lit: true }), 15);
        assert_eq!(reading_level(CompareReading::CopperBulb { lit: false }), 0);
        assert_eq!(reading_level(CompareReading::Rotation(0)), 1);
        assert_eq!(reading_level(CompareReading::Rotation(7)), 8);
        assert_eq!(reading_level(CompareReading::LastSlot(6)), 6);
        assert_eq!(reading_level(CompareReading::Disc(12)), 12);
        assert_eq!(
            reading_level(CompareReading::Level { value: 3, max: 3 }),
            15
        );
        assert_eq!(reading_level(CompareReading::StatuePose(4)), 4);
    }
}
