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
    let show_hopper = game.visible_production();
    let marks: Vec<_> = game
        .pipe_cargo()
        .into_iter()
        .filter(|c| show_hopper || (c.from != Some(c.cell) && c.to != Some(c.cell)))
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
    cubes.extend(game.materials().into_iter().map(|(center, color)| Cube {
        center,
        size: [MATERIAL_SIDE; 3],
        color,
        glow: 0.15,
    }));
    cubes.extend(crate::bee_cubes::nearby_bees(game));
    cubes
}

#[cfg(not(feature = "factory"))]
pub(crate) fn factory_cubes(game: &mut VoxelGame) -> Vec<Cube> {
    crate::bee_cubes::nearby_bees(game)
}
