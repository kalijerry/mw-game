//! 看冰的场景：从左到右是普通冰、浮冰、蓝冰，前排一格厚，后排三格厚，背后立着原木和火把，好看透不透。

use crate::hosted::fill;
use anyhow::Result;
use mw_network::authority::Scene;

const KINDS: [&str; 3] = ["ice", "pack_ice", "blue_ice"];

pub(crate) const GOODS: &[(&str, u32)] = &[("ice", 64), ("pack_ice", 64), ("blue_ice", 64)];

pub(crate) fn build(scene: &mut Scene<'_>) -> Result<()> {
    for (i, kind) in KINDS.iter().enumerate() {
        let x = i as i32 * 5 - 6;
        fill(scene, x..=x + 2, 1..=2, -6..=-6, kind)?;
        fill(scene, x..=x + 2, 1..=3, -13..=-11, kind)?;
        fill(scene, x + 1..=x + 1, 1..=4, -15..=-15, "log")?;
        fill(scene, x + 2..=x + 2, 1..=1, -8..=-8, "torch_floor")?;
    }
    Ok(())
}
