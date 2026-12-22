//! 压板线：几台大件并排放成一条线，线越长一批压得越多。
//!
//! 线由四种部件排成一行，都朝同一边，各占一格宽：站在正面看，右端是加热炉，左端是卷取机，
//! 中间是一到三台机架，其中一台是主机架（五档压板机，窗口、进出料和用电都在它身上）。
//! 主机架单独放也能用，一次压一份；连成线后整批压，工时和用电不变。
//!
//! 这里只认“排得对不对”，不碰机器状态；单机、服务端和画面共用同一个判断。

use mw_world::body::turned;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry};

/// 主机架，也是整条线的机器。
pub const PRESS: &str = "base:press_t5";
/// 部件的方块键：加装机架、加热炉、卷取机。
pub const PART_KEYS: [&str; 3] = ["mill_stand", "mill_furnace", "mill_coiler"];
/// 一条线最多几台机架，主机架算在内。
pub const MAX_STANDS: usize = 3;
/// 一到三台机架各自一批最多压几份（暂定）。
pub const LINE_RUNS: [u32; MAX_STANDS] = [8, 24, 64];

/// 线上的一种部件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// 主机架。
    Press,
    /// 加装机架。
    Stand,
    /// 加热炉。
    Furnace,
    /// 卷取机。
    Coiler,
}

/// 一条排好的线。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    /// 主机架的主格。
    pub press: BlockPos,
    /// 加热炉的主格，线从这里数起。
    pub start: BlockPos,
    /// 几台机架，1 到 [`MAX_STANDS`]。
    pub stands: usize,
    /// 朝向，0 北、1 东、2 南、3 西。
    pub turn: u8,
}

/// 看一处排得怎样的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    /// 排成了线。
    Line(Line),
    /// 没排成。
    Broken,
    /// 旁边的区块没载入，说不准。
    Unloaded,
}

/// 各部件在当前方块表里的编号（朝北的那个）。
#[derive(Clone, Copy, Debug, Default)]
pub struct Parts([Option<BlockId>; 4]);

impl Parts {
    /// 按方块表解析；缺哪种，哪种就认不出。
    pub fn new(reg: &dyn BlockRegistry) -> Self {
        let part = |key: &str| reg.lookup(&format!("base:{key}"));
        let [stand, furnace, coiler] = PART_KEYS;
        Self([reg.lookup(PRESS), part(stand), part(furnace), part(coiler)])
    }

    /// `block` 是哪种部件、朝哪边。
    pub fn of(&self, block: BlockId) -> Option<(Part, u8)> {
        let kinds = [Part::Press, Part::Stand, Part::Furnace, Part::Coiler];
        self.0.iter().zip(kinds).find_map(|(first, part)| {
            let turn = block.0.checked_sub((*first)?.0).filter(|t| *t < 4)?;
            Some((part, turn as u8))
        })
    }

    /// 从线上任意一台的主格 `at` 看整条线。
    pub fn line(&self, world: &dyn BlockAccess, at: BlockPos) -> Found {
        let Some(block) = world.block(at) else {
            return Found::Unloaded;
        };
        let Some((part, turn)) = self.of(block) else {
            return Found::Broken;
        };
        // 先走到加热炉那一端，再往卷取机那一端数。
        let step = |pos: BlockPos, k: i32| pos.offset(turned([k, 0, 0], turn));
        let mut start = at;
        let mut kind = part;
        let mut walked = 0;
        while kind != Part::Furnace {
            start = step(start, -1);
            walked += 1;
            match world.block(start).map(|b| self.of(b)) {
                None => return Found::Unloaded,
                Some(Some((next, t))) if t == turn && walked <= MAX_STANDS + 1 => kind = next,
                Some(_) => return Found::Broken,
            }
            if kind == Part::Coiler {
                return Found::Broken;
            }
        }
        let mut press = None;
        for n in 0..=MAX_STANDS {
            let pos = step(start, n as i32 + 1);
            let Some(block) = world.block(pos) else {
                return Found::Unloaded;
            };
            match self.of(block).filter(|(_, t)| *t == turn) {
                Some((Part::Stand, _)) => {}
                Some((Part::Press, _)) if press.is_none() => press = Some(pos),
                Some((Part::Coiler, _)) => {
                    return press.map_or(Found::Broken, |press| {
                        Found::Line(Line {
                            press,
                            start,
                            stands: n,
                            turn,
                        })
                    });
                }
                _ => return Found::Broken,
            }
        }
        Found::Broken
    }
}

impl Line {
    /// 线上每一台的主格，从加热炉数到卷取机。
    pub fn homes(&self) -> impl Iterator<Item = BlockPos> {
        let (start, turn) = (self.start, self.turn);
        (0..self.stands as i32 + 2).map(move |k| start.offset(turned([k, 0, 0], turn)))
    }

    /// 一批最多压几份。
    pub fn runs(&self) -> u32 {
        LINE_RUNS[self.stands.clamp(1, MAX_STANDS) - 1]
    }
}
