//! 走路：照找好的路一步步走过去，路上该挖的挖、该垫的垫。

use crate::bot::{Bot, Stuck, DT};
use crate::diary::Doing;
use crate::path::{mid, Step};
use glam::Vec3;
use mw_player::FrameInput;
use mw_world::{BlockId, BlockPos, BlockRegistry};
mod stride;

/// 垫脚用的方块，按先后取。
pub const FILLER: [&str; 7] = [
    "cobble",
    "dirt",
    "sandstone",
    "limestone",
    "stone",
    "deep_stone",
    "red_sand",
];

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
        let (mut spot, mut idle) = (self.cell(), 0);
        while !there(self, self.cell()) {
            if self.late() {
                return Err("超过时限".into());
            }
            self.mind_night();
            self.await_ground();
            self.unbury();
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

    /// 塌下来的沙子、沙砾埋住了自己：先挖头上那格再挖脚下那格，挖完又落下来就接着挖。
    fn unbury(&mut self) {
        for _ in 0..16 {
            let me = self.cell();
            let buried = [me.offset([0, 1, 0]), me]
                .into_iter()
                .find(|&p| self.is_solid(p));
            let Some(p) = buried else {
                return;
            };
            self.diary
                .note(format!("被 {} 埋住了，先挖开", self.name(p)));
            if self.break_cell(p).is_err() {
                return;
            }
            self.wait(0.8);
        }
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
}
