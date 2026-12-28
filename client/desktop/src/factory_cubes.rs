//! 叠在画面上的小方块：带和管里的货、机器进出面、搬运车、列车、标签牌和蜂巢边的蜜蜂。
//! 游戏窗口和无窗口出图共用这一份，出的图才和玩家看到的一样。

use mw_play::VoxelGame;
use mw_scene::scene::{CargoMark, Cube, FluidMark};

/// 料位上那块料的边长。
#[cfg(feature = "factory")]
const MATERIAL_SIDE: f32 = 0.25;

/// 单机读本机工厂线，联机读服务端回来的。
#[cfg(feature = "factory")]
pub(crate) fn factory_cubes(game: &mut VoxelGame) -> Vec<Cube> {
    let marks: Vec<_> = game
        .pipe_cargo()
        .into_iter()
        .map(|c| CargoMark {
            cell: c.cell,
            from: c.from,
            to: c.to,
            permille: c.permille,
            count: c.count,
            color: c.color,
        })
        .collect();
    let mut cubes = mw_scene::scene::cargo_cubes(&marks);
    let flows: Vec<_> = game
        .pipe_flows()
        .into_iter()
        .map(|f| FluidMark {
            cell: f.cell,
            from: f.from,
            to: f.to,
            color: f.color,
            flowing: f.flowing,
        })
        .collect();
    cubes.extend(mw_scene::scene::flow_cubes(&flows, game.flow_clock_ms()));
    cubes.extend(crate::voxel_view::face_cubes(&game.face_marks()));
    cubes.extend(crate::cart_cubes::cart_cubes(&game.carts()));
    cubes.extend(crate::train_cubes::train_cubes(&game.trains()));
    cubes.extend(crate::tag_plates::tag_cubes(&game.tag_plates()));
    cubes.extend(stall_cubes(game));
    cubes.extend(game.materials().into_iter().map(|(center, color)| Cube {
        center,
        size: [MATERIAL_SIDE; 3],
        color,
        glow: 0.15,
    }));
    cubes.extend(crate::bee_cubes::nearby_bees(game));
    cubes
}

/// 停工机器头顶的图标。
#[cfg(feature = "factory")]
fn stall_cubes(game: &VoxelGame) -> Vec<Cube> {
    use mw_play::stall_marks::Motion;
    use mw_scene::scene::Sign;
    let signs: Vec<_> = game
        .stall_signs()
        .into_iter()
        .filter_map(|s| {
            let sign = match s.why {
                Motion::Idle | Motion::Run => return None,
                Motion::Starved => Sign::Starved,
                Motion::Unpowered => Sign::Unpowered,
                Motion::Blocked => Sign::Blocked,
                Motion::WrongPower => Sign::WrongPower,
                Motion::Halted => Sign::Halted,
            };
            Some((s.top, sign))
        })
        .collect();
    mw_scene::scene::stall_cubes(&signs, game.player().body.pos.to_array())
}

#[cfg(not(feature = "factory"))]
pub(crate) fn factory_cubes(game: &mut VoxelGame) -> Vec<Cube> {
    crate::bee_cubes::nearby_bees(game)
}
