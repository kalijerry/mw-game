//! 只摆方块的场景。坐标以出生点为原点，`-z` 是北，也就是进场时面朝的方向。

use crate::hosted::{at, fill};
use anyhow::Result;
use mw_network::authority::Scene;

/// 熔星炉控制器相对炉底的高度。
const FORGE_HEIGHT: i32 = 111;

/// 看全局光照：白房间左红墙右绿墙，屋顶开一条天窗，后墙的门通进拐弯的石洞。
pub(crate) fn global_light(scene: &mut Scene<'_>) -> Result<()> {
    // 房间里面宽 11、深 13、高 5，朝南留门。
    fill(scene, -6..=6, 0..=0, -13..=1, "cloth_white")?;
    fill(scene, -6..=6, 6..=6, -13..=1, "cloth_white")?;
    fill(scene, -6..=6, 1..=5, -13..=-13, "cloth_white")?;
    fill(scene, -6..=6, 1..=5, 1..=1, "cloth_white")?;
    fill(scene, -6..=-6, 1..=5, -12..=0, "cloth_red")?;
    fill(scene, 6..=6, 1..=5, -12..=0, "cloth_green")?;
    fill(scene, 0..=0, 1..=3, -9..=-9, "cloth_white")?;
    fill(scene, -4..=4, 6..=6, -7..=-5, "air")?;
    fill(scene, -1..=1, 1..=3, 1..=1, "air")?;
    // 石洞：从后墙往北，再向东拐，深处没有灯。
    fill(scene, -6..=10, 1..=5, -30..=-14, "stone")?;
    fill(scene, -4..=-2, 1..=3, -26..=-13, "air")?;
    fill(scene, -1..=7, 1..=3, -26..=-24, "air")?;
    Ok(())
}

/// 一间石屋，屋里屋外都埋着炸药。
pub(crate) fn blast(scene: &mut Scene<'_>) -> Result<()> {
    fill(scene, -6..=6, 1..=6, -22..=-12, "cobble")?;
    fill(scene, -5..=5, 1..=5, -21..=-13, "air")?;
    fill(scene, -1..=1, 1..=3, -12..=-12, "air")?;
    fill(scene, -4..=-3, 3..=4, -12..=-12, "glass")?;
    fill(scene, 3..=4, 3..=4, -12..=-12, "glass")?;
    fill(scene, -6..=6, 7..=7, -22..=-12, "planks")?;
    fill(scene, -2..=2, 1..=2, -19..=-17, "tnt")?;
    // 屋外单独一块，点它看连锁之前的单个爆炸。
    fill(scene, 8..=8, 1..=1, -8..=-8, "tnt")?;
    Ok(())
}

/// 指挥台、工程仓和一块高低不平的地。
pub(crate) fn console(scene: &mut Scene<'_>) -> Result<()> {
    fill(scene, -16..=-6, 1..=2, -24..=-14, "dirt")?;
    fill(scene, -13..=-9, 3..=4, -21..=-17, "dirt")?;
    fill(scene, 6..=16, -2..=0, -24..=-14, "air")?;
    fill(scene, 0..=0, 1..=1, -3..=-3, "command_post")?;
    fill(scene, 3..=3, 1..=1, -3..=-3, "work_depot")?;
    Ok(())
}

/// 只放一个熔星炉控制器在它该在的高度，玩家飞在旁边，一键搭建由玩家自己点。
pub(crate) fn forge(scene: &mut Scene<'_>) -> Result<()> {
    scene.put(at(0, 1 + FORGE_HEIGHT, -50), "star_forge_core_controller")
}

/// 只放一个三轴天仪控制器，玩家站在跟前，一键搭建由玩家自己点。
pub(crate) fn gyro(scene: &mut Scene<'_>) -> Result<()> {
    scene.put(at(0, 2, -4), "gyro_forge_controller")
}

/// 正北 `gap` 格起摆一整块 `w`×`h`×`d` 的炸药，一根信号线接到玩家面前的拉杆，隔远处点燃。
///
/// `gap` 按实测的坑半径留足，炸完玩家脚下还是实地。
fn pile(scene: &mut Scene<'_>, [w, h, d]: [i32; 3], gap: i32) -> Result<()> {
    let near = -gap;
    let west = -(w / 2);
    fill(
        scene,
        west..=west + w - 1,
        1..=h,
        near - d + 1..=near,
        "tnt",
    )?;
    fill(scene, 0..=0, 1..=1, near + 1..=-3, "signal_wire")?;
    fill(scene, 0..=0, 1..=1, -2..=-2, "lever")?;
    Ok(())
}

/// 正好一千个炸药。
pub(crate) fn blast_1k(scene: &mut Scene<'_>) -> Result<()> {
    pile(scene, [10, 10, 10], 52)
}

/// 正好一万个炸药。
pub(crate) fn blast_10k(scene: &mut Scene<'_>) -> Result<()> {
    pile(scene, [25, 16, 25], 60)
}

/// 正好五万个炸药。
pub(crate) fn blast_50k(scene: &mut Scene<'_>) -> Result<()> {
    pile(scene, [50, 20, 50], 70)
}

/// 看插帧的陈列：由近到远几排东西，平移时近的移得快、远的移得慢，细栏杆最容易看出错。
pub(crate) fn framegen(scene: &mut Scene<'_>) -> Result<()> {
    const COLORS: [&str; 4] = ["brick", "planks", "stone", "glass"];
    for (i, x) in (-32..=32).step_by(4).enumerate() {
        let name = COLORS[i % COLORS.len()];
        fill(scene, x..=x, 1..=3 + (i as i32 % 3), -8..=-8, name)?;
        fill(
            scene,
            x + 1..=x + 2,
            1..=8 + (i as i32 % 4),
            -20..=-19,
            name,
        )?;
    }
    fill(scene, -32..=32, 1..=1, -4..=-4, "fence_wood")?;
    fill(scene, -32..=32, 1..=12, -32..=-32, "stone")?;
    Ok(())
}
