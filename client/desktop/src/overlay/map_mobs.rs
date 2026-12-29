//! 雷达：地图上的生物、玩家、掉落物和其他实体。小地图和全屏地图共用，每类能在设置里关掉。
//!
//! 生物画头像或黄点，敌怪套红边；玩家白色带朝向；掉落物红色小方块；船、车、飞着的箭等紫点。
//! 数据取自游戏当前的实例表和掉落物（联机时就是服务端已经发来的那些），玩家由窗口循环从
//! 联机可见名单填，这里不向服务端多要数据。上下差太远的不画，地图没读到的地方也不画。

use super::map_heads::{head_of, Head};
use super::map_view::MapView;
use egui::{Align2, Color32, FontId, Painter, Pos2, Stroke};
use mw_map::MapCache;
use mw_play::VoxelGame;
use mw_ui::i18n::tr_args;
use mw_ui::settings::{MapMark, MapMarks};
use mw_world::Coord;

/// 和玩家高度差在这以内才画，格。
const BAND: f64 = 24.;
const DOT: f32 = 3.5;
/// 头像边长，点。
const HEAD: f32 = 10.;
const NAME_SIZE: f32 = 10.;

const HOSTILE: Color32 = Color32::from_rgb(230, 50, 45);
const FRIENDLY: Color32 = Color32::from_rgb(255, 225, 50);
const ITEM: Color32 = Color32::from_rgb(235, 60, 55);
const OTHER: Color32 = Color32::from_rgb(180, 100, 235);

/// 按种类名归类。船、矿车、飞行中的箭和工程单位算“其他实体”。
fn kind_of(name: &str) -> MapMark {
    let n = name.strip_prefix("base:").unwrap_or(name);
    if matches!(n, "boat" | "cart") || n.starts_with("shot_") || n.starts_with("crew_") {
        MapMark::Other
    } else if n.starts_with("mob_") {
        MapMark::Hostile
    } else if matches!(n, "villager" | "wandering_trader") {
        MapMark::Villager
    } else {
        MapMark::Animal
    }
}

/// 这个位置在地图上是否已经画出来。
fn explored(map: &MapCache, pos: [f64; 3]) -> bool {
    let cell = |v: f64| v.floor() as Coord;
    map.get(cell(pos[0]), cell(pos[2])).is_some()
}

/// 一个别的玩家。
#[derive(Clone, Copy, Debug)]
pub(crate) struct PlayerDot {
    /// 联机编号。
    pub id: u64,
    /// 脚底位置。
    pub feet: [f64; 3],
    /// 朝向，弧度，和本机玩家的 `yaw` 同一套。
    pub yaw: f32,
}

struct Mark {
    at: [f64; 2],
    mark: MapMark,
    head: Option<&'static Head>,
    name: Option<String>,
}

/// 这一帧要画的东西。
#[derive(Default)]
pub(crate) struct Dots {
    marks: Vec<Mark>,
    /// 联机时的其他玩家，窗口循环每帧整份换掉。
    pub players: Vec<PlayerDot>,
    /// 设置里开着哪几类。
    pub show: MapMarks,
    /// 服务器关掉了雷达。
    pub blocked: bool,
}

impl Dots {
    /// 重新收一遍玩家附近高度的生物和掉落物。地图还没读到的地方是黑的，那里的不收。
    pub fn collect(&mut self, game: &VoxelGame, map: &MapCache) {
        let y = game.player().body.pos.y;
        let near = |pos: [f64; 3]| (pos[1] - y).abs() <= BAND && explored(map, pos);
        let show = self.show;
        self.marks.clear();
        // 掉落物先收，画在生物下面。
        if show.shows(MapMark::Item) {
            let items = game.loose_items().filter(|d| near(d.pos));
            self.marks.extend(items.map(|d| Mark {
                at: [d.pos[0], d.pos[2]],
                mark: MapMark::Item,
                head: None,
                name: None,
            }));
        }
        let heads = show.shows(MapMark::Heads);
        let names = show.shows(MapMark::Names);
        let seen = game.actor_instances_where(1.0, |m| near(m.curr_pos_mm.map(|v| v as f64 / 1e3)));
        for a in seen.iter().filter(|a| near(a.pos)) {
            let mark = kind_of(&a.kind_name);
            if !show.shows(mark) {
                continue;
            }
            let creature = mark != MapMark::Other;
            self.marks.push(Mark {
                at: [a.pos[0], a.pos[2]],
                mark,
                head: head_of(&a.kind_name).filter(|_| heads),
                name: (names && creature).then(|| game.actor_label(a.id, &a.kind_name)),
            });
        }
    }

    /// 按投影 `view` 画到一张地图上。
    pub fn draw(&self, p: &Painter, view: &MapView) {
        if self.blocked {
            return;
        }
        for m in self.marks.iter().filter(|m| self.show.shows(m.mark)) {
            let c = view.place(m.at[0], m.at[1]);
            if !view.visible(c, HEAD / 2.) {
                continue;
            }
            draw_mark(p, c, m);
            if let Some(name) = &m.name {
                label(p, view, c, name);
            }
        }
        if !self.show.shows(MapMark::Player) {
            return;
        }
        for dot in self
            .players
            .iter()
            .filter(|d| (d.feet[1] - view.y).abs() <= BAND)
        {
            let c = view.place(dot.feet[0], dot.feet[2]);
            if view.visible(c, DOT) {
                super::map_draw::arrow_of(p, c, view.heading(dot.yaw), 6., Color32::WHITE);
                if self.show.shows(MapMark::Names) {
                    let name = tr_args("desk.net.player_row", &[("id", &dot.id.to_string())]);
                    label(p, view, c, &name);
                }
            }
        }
    }
}

fn draw_mark(p: &Painter, c: Pos2, m: &Mark) {
    let black = Stroke::new(1_f32, Color32::BLACK);
    match (m.mark, m.head) {
        (MapMark::Item, _) => {
            let square = egui::Rect::from_center_size(c, egui::vec2(4., 4.));
            p.rect_filled(square.expand(1.), 0., Color32::BLACK);
            p.rect_filled(square, 0., ITEM);
        }
        (MapMark::Other, _) => {
            p.circle(c, DOT, OTHER, black);
        }
        (MapMark::Hostile, Some(head)) => head.draw(p, c, HEAD, HOSTILE),
        (_, Some(head)) => head.draw(p, c, HEAD, Color32::BLACK),
        (MapMark::Hostile, None) => {
            p.circle(c, DOT + 0.5, FRIENDLY, Stroke::new(2_f32, HOSTILE));
        }
        (_, None) => {
            p.circle(c, DOT, FRIENDLY, black);
        }
    }
}

/// 名字写在标记下面，垫一个黑影保证读得清。出了图框的部分不画。
fn label(p: &Painter, view: &MapView, at: Pos2, text: &str) {
    let p = p.with_clip_rect(view.rect);
    let at = at + egui::vec2(0., HEAD / 2. + 1.);
    let font = FontId::proportional(NAME_SIZE);
    let shadow = at + egui::vec2(1., 1.);
    p.text(
        shadow,
        Align2::CENTER_TOP,
        text,
        font.clone(),
        Color32::BLACK,
    );
    p.text(at, Align2::CENTER_TOP, text, font, Color32::WHITE);
}

#[cfg(all(test, feature = "claims", feature = "factory"))]
mod tests {
    use super::super::tests_rig::rig;
    use super::*;

    #[test]
    fn kinds_sort_into_hostile_friendly_and_other() {
        assert_eq!(kind_of("base:mob_crawler"), MapMark::Hostile);
        assert_eq!(kind_of("base:animal_dairy"), MapMark::Animal);
        assert_eq!(kind_of("base:villager"), MapMark::Villager);
        assert_eq!(kind_of("base:wandering_trader"), MapMark::Villager);
        for name in [
            "base:boat",
            "base:cart",
            "base:shot_arrow",
            "base:shot_ball",
            "base:crew_truck",
        ] {
            assert_eq!(kind_of(name), MapMark::Other, "{name}");
        }
    }

    #[test]
    fn only_explored_creatures_near_the_players_height_are_collected() {
        let dir = tempfile::tempdir().unwrap();
        let (mut overlay, mut b, _) = rig(dir.path());
        let at = b.game.player().body.pos;
        let mm = |dx: f64, dy: f64| [at.x + dx, at.y + dy, at.z].map(|v| (v * 1000.) as Coord);
        // 等周围区块载入、地图读到脚下（地图只读到玩家周围 80 格）。
        let under = |o: &crate::overlay::Overlay| explored(&o.cache, [at.x, at.y, at.z]);
        for _ in 0..2000 {
            b.frame(mw_player::FrameInput::default());
            overlay.update(&b.game, 0.05, 0., false);
            if under(&overlay) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(under(&overlay));
        overlay.dots.collect(&b.game, &overlay.cache);
        let before = overlay.dots.marks.len();
        // 召生物走服务端：近处一只、低处一只、远处一只（方块数，和原先的毫米坐标一致）。
        for (dx, dy) in [(0., 0.), (0., -60.), (500., 0.)] {
            let [x, y, z] = mm(dx, dy).map(|v| v as f64 / 1000.);
            b.net
                .server_command(format!("/summon base:animal_dairy {x} {y} {z} persistent"));
        }
        b.settle().unwrap();
        b.until("召来的生物到齐", |b| {
            b.game
                .actor_instances(1.0)
                .iter()
                .any(|a| a.kind_name == "base:animal_dairy")
        })
        .unwrap();
        b.beats(20).unwrap();
        overlay.update(&b.game, 0.05, 0., false);
        overlay.dots.collect(&b.game, &overlay.cache);
        assert_eq!(overlay.dots.marks.len(), before + 1);
    }
}
