//! 光照叠加：隔一会儿扫一遍脚下附近，在落在设定光照范围里的地面上贴红色小方片。

use super::Overlay;
use mw_play::VoxelGame;
use mw_player::CellVec;
use mw_scene::scene::Cube;
use mw_ui::settings::LightGrid;

/// 隔几帧重扫一次（走动一格时立即重扫）。
const EVERY: u32 = 30;
const COLOR: u32 = 0xff3030;
/// 方片边长和厚度：小于一格，露出底下的方块。
const SIDE: f32 = 0.35;
const THICK: f32 = 0.02;

/// 光照叠加的状态。
#[derive(Default)]
pub(crate) struct LightMarks {
    pub(super) show: LightGrid,
    cells: Vec<CellVec>,
    at: Option<CellVec>,
    age: u32,
}

impl LightMarks {
    /// 每帧调用；关着时清空。
    pub(super) fn read(&mut self, game: &VoxelGame) {
        if !self.show.on {
            self.cells.clear();
            self.at = None;
            return;
        }
        let here = mw_player::cell_at(game.player().body.pos);
        self.age += 1;
        if self.at == Some(here) && self.age < EVERY {
            return;
        }
        (self.at, self.age) = (Some(here), 0);
        self.cells = game.lit_ground(here, self.show.min, self.show.max);
    }

    fn cubes(&self) -> impl Iterator<Item = Cube> + '_ {
        self.cells.iter().map(|c| Cube {
            center: [c.x as f64 + 0.5, c.y as f64 + 0.02, c.z as f64 + 0.5],
            size: [SIDE, THICK, SIDE],
            color: COLOR,
            glow: 1.,
        })
    }
}

impl Overlay {
    /// 本帧要叠进画面的光照标记。
    pub(crate) fn light_cubes(&self) -> impl Iterator<Item = Cube> + '_ {
        self.lights.cubes()
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::rig;
    use super::*;

    #[test]
    fn marks_dark_ground_only_when_on_and_in_range() {
        let (mut o, mut game, _) = rig();
        for _ in 0..600 {
            game.frame(&Default::default(), 1. / 60.);
            let here = mw_player::cell_at(game.player().body.pos);
            if game.light_at(here).is_some() && !game.lit_ground(here, 0, 15).is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        o.lights.read(&game);
        assert_eq!(o.light_cubes().count(), 0, "默认关着");
        o.lights.show = LightGrid {
            on: true,
            min: 0,
            max: 15,
        };
        o.lights.read(&game);
        let all = o.light_cubes().count();
        assert!(all > 0);
        // 白天露天没有方块光：0 到 0 和全范围一样，1 到 15 一格也不标。
        o.lights.show.min = 1;
        o.lights.at = None;
        o.lights.read(&game);
        assert!(o.light_cubes().count() < all);
    }
}
