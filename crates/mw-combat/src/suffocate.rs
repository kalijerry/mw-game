//! 敌对生物头部陷入实心方块时的窒息判定与节奏常量。
//!
//! 伤害间隔（500 ms）与单次伤害（1 点）与玩家体征一致，仅依赖整数毫米坐标与游戏时间，
//! 单机与独立服务端共用同一套规则。

use mw_coord::{coord, Coord};

/// 生物头部陷入实心不透明方块时的窒息扣血间隔（游戏毫秒），与玩家一致。
pub const MOB_SUFFOCATE_INTERVAL_MS: u64 = 500;
/// 生物每次窒息扣除的生命值，与玩家一致。
pub const MOB_SUFFOCATE_DAMAGE: u32 = 1;
/// 单次追赶允许的最大窒息扣血次数，防止长休眠后无界循环。
pub const MOB_SUFFOCATE_MAX_TICKS: u64 = 40;
/// 敌怪窒息检测用的眼高（毫米），与视线起点一致。
pub const MOB_EYE_Y_MM: i32 = 1_500;
/// 敌怪头部窒息检测盒的水平半宽（毫米）：小于身体半宽 350 mm，避免贴墙站立误触发。
pub const MOB_HEAD_HALF_WIDTH_MM: i32 = 250;
/// 敌怪头部窒息检测盒的竖直半高（毫米），覆盖 `[eye - 100, eye + 100)`。
pub const MOB_HEAD_HALF_HEIGHT_MM: i32 = 100;

/// 脚位在 `pos_mm` 的生物头部检测盒是否与任一可致窒息方块重叠。
///
/// 检测盒为水平 `[-head_hw_mm, +head_hw_mm)`、竖直 `[eye_y_mm - eye_half_h_mm, eye_y_mm + eye_half_h_mm)`。
/// `suffocates` 返回该格是否为可致窒息的实心不透明方块（未加载区块须返回 `false`）。
pub fn head_suffocates(
    pos_mm: [Coord; 3],
    head_hw_mm: i32,
    eye_y_mm: i32,
    eye_half_h_mm: i32,
    suffocates: impl Fn([Coord; 3]) -> bool,
) -> bool {
    let hw = coord(head_hw_mm.max(1));
    let hh = coord(eye_half_h_mm.max(1));
    let eye = pos_mm[1] + coord(eye_y_mm);
    let x0 = (pos_mm[0] - hw).div_euclid(1_000);
    let x1 = (pos_mm[0] + hw - 1).div_euclid(1_000);
    let y0 = (eye - hh).div_euclid(1_000);
    let y1 = (eye + hh - 1).div_euclid(1_000);
    let z0 = (pos_mm[2] - hw).div_euclid(1_000);
    let z1 = (pos_mm[2] + hw - 1).div_euclid(1_000);
    for x in x0..=x1 {
        for y in y0..=y1 {
            for z in z0..=z1 {
                if suffocates([x, y, z]) {
                    return true;
                }
            }
        }
    }
    false
}
