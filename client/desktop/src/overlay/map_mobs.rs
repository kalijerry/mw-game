//! 地图上的生物和其他玩家：敌怪红点，动物绿点，村民黄点，玩家白色带朝向。
//! 小地图和全屏地图共用，每类能在设置里关掉。
//!
//! 生物取自游戏当前的实例表（联机时就是服务端已经发来的那些），玩家由窗口循环从
//! 联机可见名单填，这里不向服务端多要数据。上下差太远的不画，免得地底洞里的敌怪叠在地表上。

use super::map_view::MapView;
use egui::{Color32, Painter, Stroke};
use mw_map::MapCache;
use mw_play::VoxelGame;
use mw_ui::settings::{MapMark, MapMarks};
use mw_world::Coord;

/// 和玩家高度差在这以内才画，格。
const BAND: f64 = 24.;
const DOT: f32 = 3.5;

/// 按种类名归类；船、矿车、飞行中的箭和工程单位不是生物，不上图。
fn kind_of(name: &str) -> Option<MapMark> {
    let n = name.strip_prefix("base:").unwrap_or(name);
    if matches!(n, "boat" | "cart") || n.starts_with("shot_") || n.starts_with("crew_") {
        None
    } else if n.starts_with("mob_") {
        Some(MapMark::Hostile)
    } else if n == "villager" {
        Some(MapMark::Villager)
    } else {
        Some(MapMark::Animal)
    }
}

/// 这个位置在地图上是否已经画出来。
fn explored(map: &MapCache, pos: [f64; 3]) -> bool {
    let cell = |v: f64| v.floor() as Coord;
    map.get(cell(pos[0]), cell(pos[2])).is_some()
}

fn color_of(mark: MapMark) -> Color32 {
    match mark {
        MapMark::Hostile => Color32::from_rgb(230, 50, 45),
        MapMark::Animal => Color32::from_rgb(90, 230, 90),
        MapMark::Villager => Color32::from_rgb(255, 215, 40),
        MapMark::Player => Color32::WHITE,
    }
}

/// 一个别的玩家。
#[derive(Clone, Copy, Debug)]
pub(crate) struct PlayerDot {
    /// 脚底位置。
    pub feet: [f64; 3],
    /// 朝向，弧度，和本机玩家的 `yaw` 同一套。
    pub yaw: f32,
}

/// 这一帧要画的点。
#[derive(Default)]
pub(crate) struct Dots {
    creatures: Vec<([f64; 2], MapMark)>,
    /// 联机时的其他玩家，窗口循环每帧整份换掉。
    pub players: Vec<PlayerDot>,
    /// 设置里开着哪几类。
    pub show: MapMarks,
}

impl Dots {
    /// 重新收一遍玩家附近高度的生物。地图还没读到的地方是黑的，那里的不收。
    pub fn collect(&mut self, game: &VoxelGame, map: &MapCache) {
        let y = game.player().body.pos.y;
        self.creatures.clear();
        self.creatures.extend(
            game.actor_instances(1.0)
                .iter()
                .filter(|a| (a.pos[1] - y).abs() <= BAND && explored(map, a.pos))
                .filter_map(|a| Some(([a.pos[0], a.pos[2]], kind_of(&a.kind_name)?))),
        );
    }

    /// 按投影 `view` 画到一张地图上。
    pub fn draw(&self, p: &Painter, view: &MapView) {
        let shown = self.creatures.iter().filter(|c| self.show.shows(c.1));
        for &([x, z], kind) in shown {
            let c = view.place(x, z);
            if view.visible(c, DOT) {
                p.circle(c, DOT, color_of(kind), Stroke::new(1_f32, Color32::BLACK));
            }
        }
        for dot in self
            .players
            .iter()
            .filter(|d| (d.feet[1] - view.y).abs() <= BAND)
        {
            let c = view.place(dot.feet[0], dot.feet[2]);
            if view.visible(c, DOT) {
                super::map_draw::arrow_of(
                    p,
                    c,
                    view.heading(dot.yaw),
                    6.,
                    color_of(MapMark::Player),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests_singleplayer::rig;
    use super::*;

    #[test]
    fn kinds_sort_into_colors_and_vehicles_stay_off_the_map() {
        assert_eq!(kind_of("base:mob_crawler"), Some(MapMark::Hostile));
        assert_eq!(kind_of("base:animal_dairy"), Some(MapMark::Animal));
        assert_eq!(kind_of("base:villager"), Some(MapMark::Villager));
        for name in [
            "base:boat",
            "base:cart",
            "base:shot_arrow",
            "base:crew_truck",
        ] {
            assert_eq!(kind_of(name), None, "{name}");
        }
    }

    #[test]
    fn only_explored_creatures_near_the_players_height_are_collected() {
        let (mut overlay, mut game, _) = rig();
        let at = game.player().body.pos;
        let mm = |dx: f64, dy: f64| [at.x + dx, at.y + dy, at.z].map(|v| (v * 1000.) as Coord);
        // 地图只读到玩家周围 80 格。
        // 等周围区块载入、地图读到脚下。
        let under = |o: &crate::overlay::Overlay| explored(&o.cache, [at.x, at.y, at.z]);
        for _ in 0..2000 {
            game.frame(&Default::default(), 1. / 60.);
            overlay.update(&game, 0.05, 0., false);
            if under(&overlay) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(under(&overlay));
        overlay.dots.collect(&game, &overlay.cache);
        let before = overlay.dots.creatures.len();
        for (dx, dy) in [(0., 0.), (0., -60.), (500., 0.)] {
            game.spawn_passive_actor(mm(dx, dy), mw_runtime::Residency::Persistent);
        }
        overlay.dots.collect(&game, &overlay.cache);
        assert_eq!(overlay.dots.creatures.len(), before + 1);
    }
}
