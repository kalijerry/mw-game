//! 手持载具右键：船放到视线上的水面或方块顶面，矿车放到点中的铁轨上。

use super::motion::Rails;
use super::VoxelGame;
use glam::DVec3;
use mw_player::{cell_at, CellVec};
use mw_player::{Hit, WorldView};
use mw_transport::{is_cart_item, Boat, BoatParams, RailView};

/// 手持 `item` 时视线指着的放置点；那里放不下返回 `None`。矿车返回铁轨格的底面中心。
pub(crate) fn place_spot(
    game: &VoxelGame,
    item: &str,
    eye: DVec3,
    target: Option<Hit>,
) -> Option<DVec3> {
    if is_cart_item(item) {
        let cell = target?.cell;
        Rails(game).rail(CellVec::new(cell.x, cell.y, cell.z))?;
        return Some(cell.as_dvec3() + DVec3::new(0.5, 0.125, 0.5));
    }
    let dir = game.player().look.direction().to_array();
    let water = crate::bucket_use::first_fluid(game, eye.to_array(), dir);
    let feet = match (water, target) {
        (Some((p, _)), _) => {
            // 直接放在吃水线上，不用先沉再浮。
            let up = mw_world::fluid::SOURCE_HEIGHT - BoatParams::default().draft;
            DVec3::new(
                p.x as f64 + 0.5,
                p.y as f64 + f64::from(up),
                p.z as f64 + 0.5,
            )
        }
        (None, Some(hit)) if hit.normal.y > 0 => {
            hit.adjacent().as_dvec3() + DVec3::new(0.5, 0.0, 0.5)
        }
        _ => return None,
    };
    // 船身占的地方要空着。
    let shape = Boat::new(feet, 0.0).aabb(&BoatParams::default());
    let view = WorldView::new(game.dim.streamer.world(), &*game.registry);
    (!mw_player::collide::any_solid(&view, &shape)).then_some(feet)
}

/// 在世界视图里找下车时的安全落脚点；四周都没有干地时返回载具上方。
pub(crate) fn dismount_spot(
    view: &dyn mw_player::VoxelView,
    pos: DVec3,
    yaw: f32,
    fallback_h: f32,
) -> DVec3 {
    let free = |p: DVec3| {
        let c = cell_at(p);
        view.medium(c) == mw_player::Medium::Air
            && view.medium(c + CellVec::Y) == mw_player::Medium::Air
            && view.medium(c - CellVec::Y) == mw_player::Medium::Solid
    };
    let land = (0..8)
        .flat_map(|i| {
            let a = yaw + std::f32::consts::FRAC_PI_4 * i as f32;
            [1.3, 2.0]
                .map(move |r| pos + glam::Vec3::new(a.sin() * r, 0.0, -a.cos() * r).as_dvec3())
        })
        .flat_map(|p| [1.0, 0.0].map(|up| DVec3::new(p.x, (p.y + up).floor(), p.z)))
        .find(|&p| free(p));
    land.unwrap_or(pos + DVec3::Y * f64::from(fallback_h))
}
