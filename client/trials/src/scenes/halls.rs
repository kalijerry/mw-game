//! 进到一座正在运转的样板厂房里的场景。

use glam::Vec3;
use mw_play::VoxelGame;
use mw_showcase::ctx::{goto, settle};
use mw_world::BlockPos;

/// 电池厂房样板，备好料正在出电池包。进场站在过道西头朝东看。
pub(crate) fn battery(game: &mut VoxelGame) -> Result<(), String> {
    running_hall(game, "battery-hall", [4, 1, 12])
}

/// 铝厂房样板，备好料正在出铝板铝杆。进场站在北过道西头朝东看。
pub(crate) fn alum(game: &mut VoxelGame) -> Result<(), String> {
    running_hall(game, "alum-hall", [2, 1, 12])
}

/// 展示世界的汽车厂，备好料正在出整车。进场站在停车场东边的出车道上，朝西北看得到厂房和卷帘门。
pub(crate) fn car(game: &mut VoxelGame) -> Result<(), String> {
    running_hall(game, "car-hall", [86, 1, 60])
}

/// 电路板厂房，备好料正在出控制板。进场站在南墙外的洁净门前，朝北看进去。
pub(crate) fn pcb(game: &mut VoxelGame) -> Result<(), String> {
    running_hall(game, "pcb-hall", [30, 1, 30])
}

/// 搭好一座会运转的样板厂房，让玩家站到 `spot`（相对厂房西北下角）。
fn running_hall(game: &mut VoxelGame, id: &str, spot: [i32; 3]) -> Result<(), String> {
    let hall = mw_showcase::running_hall::ALL
        .into_iter()
        .find(|s| s.id == id)
        .ok_or(format!("缺少样板厂房 {id}"))?;
    let report = hall.build(game)?;
    if report.failed() {
        return Err(report.lines.join("\n"));
    }
    let o = hall.origin;
    let stand_at = BlockPos::new(o.x + spot[0], o.y + spot[1], o.z + spot[2]);
    mw_showcase::ctx::revive(game);
    goto(game, stand_at)?;
    game.teleport(Vec3::new(
        stand_at.x as f32 + 0.5,
        stand_at.y as f32 + 0.05,
        stand_at.z as f32 + 0.5,
    ));
    settle(game, 5);
    Ok(())
}
