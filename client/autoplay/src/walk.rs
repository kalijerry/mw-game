//! 走路：照找好的路一步步走过去，路上该挖的挖、该垫的垫。

use crate::bot::{Bot, Stuck, DT};
use crate::diary::Doing;
use crate::path::{mid, Step};
use glam::Vec3;
use mw_player::FrameInput;
use mw_world::{BlockId, BlockPos, BlockRegistry};
mod stride;

/// 垫脚用的方块，按先后取（剔除会塌方的红沙等重力方块）。
pub const FILLER: [&str; 6] = [
    "cobble",
    "dirt",
    "sandstone",
    "limestone",
    "stone",
    "deep_stone",
];

/// 单次寻路最多允许因脱困清障而重置失败计数的次数，防止无限塌方死循环。
const MAX_UNBURY_RESETS: u32 = 6;
/// 非掩埋态单次检查最多主动清理头顶悬空砂层的块数。
const MAX_OVERHANG: u32 = 8;

/// 一次脱困清障的结果。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Unbury {
    cleared: u32,
    blocked: bool,
}

fn unbury_target(
    head_solid: bool,
    feet_solid: bool,
    above_falling: bool,
    overhang_cleared: u32,
) -> Option<[i32; 3]> {
    if head_solid {
        Some([0, 1, 0])
    } else if feet_solid {
        Some([0, 0, 0])
    } else if above_falling && overhang_cleared < MAX_OVERHANG {
        Some([0, 2, 0])
    } else {
        None
    }
}

fn after_unbury(bad: u32, idle: u32, resets: u32, out: Unbury) -> (u32, u32, u32) {
    if out.cleared > 0 && !out.blocked && resets < MAX_UNBURY_RESETS {
        (0, 0, resets + 1)
    } else {
        (bad, idle, resets)
    }
}

impl Bot {
    /// 用背包里最合适的工具挖开这种方块要几秒；挖不动为 `None`。
    pub fn break_secs(&self, id: BlockId) -> Option<f32> {
        let ms = self.game.registry().def(id)?.break_ms;
        if ms == mw_world::block::UNBREAKABLE {
            return None;
        }
        let req = self.game.registry().harvest(id);
        let tool = req.and_then(|r| self.best_tool(r.kind)).map(|(_, t)| t);
        mw_world::effective_break_ms(ms, req, tool).map(|ms| ms as f32 / 1000.0)
    }

    /// 走到满足 `there` 的格子。`aim` 只用来估方向。
    pub fn go(&mut self, aim: Vec3, there: &dyn Fn(&Bot, BlockPos) -> bool) -> Result<(), Stuck> {
        let was = std::mem::replace(&mut self.diary.doing, Doing::Walk);
        let out = self.travel(aim, there);
        self.diary.doing = was;
        out
    }

    fn travel(&mut self, aim: Vec3, there: &dyn Fn(&Bot, BlockPos) -> bool) -> Result<(), Stuck> {
        let mut bad = 0;
        let mut unbury_resets = 0;
        let (mut spot, mut idle) = (self.cell(), 0);
        while !there(self, self.cell()) {
            if self.late() {
                return Err("超过时限".into());
            }
            self.mind_night();
            self.await_ground();
            let cleared = self.unbury();
            (bad, idle, unbury_resets) = after_unbury(bad, idle, unbury_resets, cleared);
            // 停下来看路也要时间；也免得原地反复找路，时钟却不走。
            self.wait(0.1);
            let Some(path) = self.route(aim, there) else {
                // 手里一块垫脚的都没有时，先从身边抠一块下来再试。
                if self.filler().is_err() && self.chip() {
                    continue;
                }
                self.note_trap(aim);
                return Err("找不到路".into());
            };
            // 原地打转，再算也是同一条路。
            idle = if spot == self.cell() { idle + 1 } else { 0 };
            spot = self.cell();
            if idle > 12 {
                return Err("原地走不动".into());
            }
            let ahead = path.len();
            for i in 0..ahead {
                if self.watch.is_some_and(|(b, n)| self.sense.count(b) > n) {
                    return Err("看见了".into());
                }
                let run = path[i..ahead.min(i + 5)]
                    .iter()
                    .all(|s| s.to.y == path[i].to.y && s.fill.is_none());
                if let Err(e) = self.step(path[i], run && ahead > i + 4) {
                    self.diary.note(format!("走不过去：{e}"));
                    let to = path[i].to;
                    *self.sore.entry([to.x, to.y, to.z]).or_default() += 1;
                    bad += 1;
                    break;
                }
            }
            if bad > 6 {
                return Err("反复走不过去".into());
            }
        }
        Ok(())
    }

    /// 塌下来的沙子、沙砾埋住了自己或头顶悬着未落的砂层：先挖头上、再挖脚下，最后清掉悬空砂层。
    fn unbury(&mut self) -> Unbury {
        let mut out = Unbury::default();
        let mut overhang = 0u32;
        for _ in 0..16 {
            let me = self.cell();
            let head_solid = self.is_solid(me.offset([0, 1, 0]));
            let feet_solid = self.is_solid(me);
            let above_falling = self.is_falling(me.offset([0, 2, 0]));
            let Some(off) = unbury_target(head_solid, feet_solid, above_falling, overhang) else {
                return out;
            };
            let p = me.offset(off);
            // 站在自己摆的矮机器上算不上掩埋，挖了整件就没了。
            if self.mine.contains(&[p.x, p.y, p.z]) {
                return out;
            }
            let tag = if off == [0, 2, 0] {
                overhang += 1;
                "悬空"
            } else {
                "掩埋"
            };
            self.diary
                .note(format!("清理{tag}方块 {}，先挖开", self.name(p)));
            if self.break_cell(p).is_err() {
                out.blocked = head_solid || feet_solid;
                return out;
            }
            out.cleared += 1;
            let wait_s = if self.is_falling(p.offset([0, 1, 0])) {
                0.8
            } else {
                0.15
            };
            self.wait(wait_s);
        }
        let me = self.cell();
        out.blocked = self.is_solid(me.offset([0, 1, 0])) || self.is_solid(me);
        out
    }

    /// 一步都走不了时，把自己和身边的方块记下来。带 `*` 的是自己摆的。
    fn note_trap(&mut self, aim: Vec3) {
        let me = self.cell();
        let mut around = Vec::new();
        for y in [2, 1, 0, -1] {
            for d in [[0, 0], [1, 0], [-1, 0], [0, 1], [0, -1]] {
                let p = me.offset([d[0], y, d[1]]);
                let own = self.mine.contains(&[p.x, p.y, p.z]);
                around.push(format!("{}{}", self.name(p), if own { "*" } else { "" }));
            }
        }
        self.diary
            .note(format!("困在 {me:?}，想去 {aim:?}，从上到下：{around:?}"));
    }

    /// 从身边挖一块能垫脚的。
    fn chip(&mut self) -> bool {
        let me = self.cell();
        let sides = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]];
        for d in sides.into_iter().flat_map(|d| [[d[0], 1, d[2]], d]) {
            let p = me.offset(d);
            if self.is_solid(p)
                && !self.mine.contains(&[p.x, p.y, p.z])
                && self.break_cell(p).is_ok()
            {
                self.wait(0.8);
                if self.filler().is_ok() {
                    return true;
                }
            }
        }
        false
    }

    fn step(&mut self, s: Step, run: bool) -> Result<(), Stuck> {
        let from = self.cell();
        let to = s.to;
        if (from.x - to.x).abs() + (from.z - to.z).abs() > 1 {
            return Err("偏离了路线".into());
        }
        let top = from.y.max(to.y) + 1;
        let mut cells: Vec<BlockPos> = (to.y..=top)
            .rev()
            .map(|y| BlockPos::new(to.x, y, to.z))
            .collect();
        if to.y > from.y {
            cells.insert(0, BlockPos::new(from.x, from.y + 2, from.z));
        }
        for c in cells {
            if self.is_solid(c) {
                self.break_cell(c)?;
            }
        }
        match s.fill {
            Some(at) if at == from => return self.pillar(from),
            Some(at) if !self.is_solid(at) => self.bridge(from, at)?,
            _ => {}
        }
        self.stride(to, run)
    }

    /// 这一格是不是实心。
    pub fn is_solid(&self, p: BlockPos) -> bool {
        self.game
            .block(p)
            .is_some_and(|b| self.game.registry().is_solid(b))
    }

    /// 自己摆的整机主格以外的格。
    fn own_fill(&self, p: BlockPos) -> bool {
        self.mine.contains(&[p.x, p.y, p.z]) && self.name(p).starts_with("base:body_")
    }

    /// 这一格是不是会塌方的重力下落方块（按注册表 `falling` 标志或砂/红沙/砂砾名兜底）。
    pub(crate) fn is_falling(&self, p: BlockPos) -> bool {
        self.game
            .block(p)
            .and_then(|b| self.game.registry().def(b))
            .is_some_and(|d| d.falling || crate::path::is_falling_name(&d.name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filler_excludes_falling_blocks() {
        for name in FILLER {
            assert!(
                !crate::path::is_falling_name(name),
                "垫脚方块不应含易塌方块 {name}"
            );
        }
        assert!(!FILLER.contains(&"red_sand"));
    }

    #[test]
    fn unbury_prioritizes_head_then_feet_then_bounded_overhang() {
        assert_eq!(unbury_target(true, true, true, 0), Some([0, 1, 0]));
        assert_eq!(unbury_target(false, true, true, 0), Some([0, 0, 0]));
        assert_eq!(unbury_target(false, false, true, 0), Some([0, 2, 0]));
        assert_eq!(
            unbury_target(false, false, true, MAX_OVERHANG),
            None,
            "悬空清理须受上限约束"
        );
        assert_eq!(unbury_target(false, false, false, 0), None);
    }

    #[test]
    fn after_unbury_resets_counters_only_within_cap_when_unblocked() {
        let ok = Unbury {
            cleared: 2,
            blocked: false,
        };
        assert_eq!(after_unbury(5, 8, 0, ok), (0, 0, 1));
        assert_eq!(
            after_unbury(5, 8, MAX_UNBURY_RESETS, ok),
            (5, 8, MAX_UNBURY_RESETS)
        );
        let stuck = Unbury {
            cleared: 2,
            blocked: true,
        };
        assert_eq!(after_unbury(5, 8, 0, stuck), (5, 8, 0));
        assert_eq!(after_unbury(5, 8, 0, Unbury::default()), (5, 8, 0));
    }
}
