//! 连锁挖掘：正前方两棵高树干和一面带矿脉的石墙，右手边一大堆土。
//! 规则默认关着，进这个场景时由桌面端给服务端和画面一起开。

use crate::hosted::{fill, settle};
use anyhow::Result;
use mw_network::authority::Scene;

pub(crate) fn build(scene: &mut Scene<'_>) -> Result<()> {
    // 两根树干，第二根带一截斜着接上去的枝。
    fill(scene, -4..=-4, 1..=9, -6..=-6, "log")?;
    fill(scene, -2..=-2, 1..=6, -6..=-6, "log")?;
    for step in 1..=4 {
        fill(
            scene,
            -2 + step..=-2 + step,
            6 + step..=6 + step,
            -6..=-6,
            "log",
        )?;
    }
    // 石墙里两条矿脉挨着走：挖哪种只带哪种。
    fill(scene, 2..=9, 1..=4, -7..=-6, "stone")?;
    for x in 2..=9 {
        let y = 1 + x % 2;
        fill(scene, x..=x, y..=y, -6..=-6, "ore_iron")?;
        fill(scene, x..=x, y + 2..=y + 2, -6..=-6, "ore_copper")?;
    }
    // 土堆超过一次的上限，看得出停在哪里。
    fill(scene, 5..=9, 1..=4, -1..=4, "dirt")?;
    settle(scene, 30)?;
    Ok(())
}
