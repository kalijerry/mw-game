//! 走位上的保命：崖边别掉下去，挤得摆不下东西时换个地方。

use crate::bot::Bot;
use crate::path::mid;
use glam::Vec3;
use mw_world::BlockPos;

/// 身边往下空这么多格才算崖：再浅摔不伤人。
const CLIFF: i32 = 4;

impl Bot {
    /// 紧挨着脚下这一格有没有会摔伤的落差。
    pub(crate) fn by_cliff(&self) -> bool {
        let here = self.cell();
        (-1..=1).any(|x| {
            (-1..=1).any(|z| {
                (0..CLIFF).all(|down| {
                    let p = here.offset([x, -down, z]);
                    !self.is_solid(p) && !self.wet(p)
                })
            })
        })
    }

    /// 这一格挨着岩浆：挖开它岩浆会涌过来，掉落物也会烧掉。
    pub(crate) fn by_lava(&self, at: BlockPos) -> bool {
        crate::sense::SIDES
            .into_iter()
            .any(|d| self.name(at.offset(d)).contains("lava"))
    }

    /// 身边摆不下东西（泡在水里、卡在坑道里）时换个地方。每次换一个方向，走不到就算了。
    pub(crate) fn make_room(&mut self, round: usize) {
        let way = [Vec3::X, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Z][round % 4];
        let from = self.feet();
        let goal = from + way * 10.0 + Vec3::Y * 3.0;
        let _ = self.go(goal, &move |bot, p| {
            let far = (mid(p) - from).with_y(0.0).length();
            far > 5.0 && !bot.wet(p) && bot.is_solid(p.offset([0, -1, 0]))
        });
    }
}
