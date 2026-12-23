//! 看玻璃的场景：正前方左边是有缝的墙，右边是无缝的墙，后排是八种颜色，近处是两排玻璃板。

use crate::hosted::fill;
use anyhow::Result;
use mw_network::authority::Scene;

const COLORS: [&str; 8] = [
    "white", "black", "red", "orange", "yellow", "green", "blue", "purple",
];

/// 进场时给的玻璃和换法要用的东西。
pub(crate) const GOODS: &[(&str, u32)] = &[
    ("glass", 64),
    ("sheet_glass", 64),
    ("glass_pane", 64),
    ("sheet_glass_pane", 64),
    ("glass_blue", 64),
    ("sheet_glass_blue", 64),
];

pub(crate) fn build(scene: &mut Scene<'_>) -> Result<()> {
    fill(scene, -7..=-2, 1..=4, -9..=-9, "glass")?;
    fill(scene, 2..=7, 1..=4, -9..=-9, "sheet_glass")?;
    // 后排每种颜色两格宽，左半有缝，右半无缝。
    for (i, color) in COLORS.iter().enumerate() {
        let x = i as i32 * 2;
        fill(
            scene,
            x - 17..=x - 16,
            1..=3,
            -14..=-14,
            &format!("glass_{color}"),
        )?;
        fill(
            scene,
            x + 1..=x + 2,
            1..=3,
            -14..=-14,
            &format!("sheet_glass_{color}"),
        )?;
    }
    // 两排玻璃板各靠一根石柱，另一头空着。
    fill(scene, -7..=-7, 1..=3, -5..=-5, "stone")?;
    fill(scene, -6..=-2, 1..=3, -5..=-5, "glass_pane")?;
    fill(scene, 7..=7, 1..=3, -5..=-5, "stone")?;
    fill(scene, 2..=6, 1..=3, -5..=-5, "sheet_glass_pane")?;
    Ok(())
}
