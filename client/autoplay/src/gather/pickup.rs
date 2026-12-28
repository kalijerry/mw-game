//! 走过去捡掉在地上的东西。

use crate::bot::Bot;
use crate::path::mid;
use glam::Vec3;
use mw_items::ItemId;
use mw_world::{BlockPos, Coord};

impl Bot {
    /// 走过去捡刚掉的东西。
    pub fn pick_up(&mut self, item: &str, had: u32) {
        let Ok(id) = self.id(item) else { return };
        for _ in 0..3 {
            if self.have(item) > had {
                return;
            }
            self.settle();
            let Some(at) = self.loose(id) else { return };
            let cell = BlockPos::new(
                at.x.floor() as Coord,
                at.y.floor() as Coord,
                at.z.floor() as Coord,
            );
            if cell.y > self.cell().y + 1 && self.filler().is_err() {
                return;
            }
            let near = move |_: &Bot, p: BlockPos| (mid(p) - at).length() < 1.5;
            if self.go(mid(cell), &near).is_err() {
                self.diary.note(format!("掉落的 {item} 捡不回来"));
                return;
            }
        }
    }

    fn loose(&self, id: ItemId) -> Option<Vec3> {
        let me = self.feet();
        // 掉进虚空的别追。
        let floor = if self.sky { me.y - 4.0 } else { f32::MIN };
        self.game
            .loose_items()
            .filter(|d| d.item == id.0)
            .map(|d| Vec3::from(d.pos.map(|v| v as f32)))
            .filter(|p| p.distance(me) < 16.0 && p.y > floor)
            .min_by(|a, b| a.distance(me).total_cmp(&b.distance(me)))
    }
}
