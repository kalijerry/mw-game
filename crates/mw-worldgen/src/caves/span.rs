//! 竖向洞穴采样。跨区块共用格点，逐列只做一次水平插值。

use super::{CaveStage, Ravine, CAVERN_FROM, CAVERN_TOP};
use crate::access::SIZE;
use crate::lattice::{Block3, Column3};
use mw_world::Coord;

pub(crate) struct CaveSpan {
    a: Block3,
    b: Block3,
    cavern: Option<Block3>,
}

impl CaveSpan {
    pub(crate) fn new(cave: &CaveStage, seed: i64, origin: [Coord; 3], top: Coord) -> Option<Self> {
        let bottom = origin[1];
        let fits = |spacing: Coord, end: Coord| {
            spacing > 0 && end.div_euclid(spacing) - bottom.div_euclid(spacing) < SIZE
        };
        let cavern_top = top.min(CAVERN_TOP - 1);
        let has_cavern = bottom <= cavern_top;
        if !fits(cave.tunnel_a.spacing, top)
            || !fits(cave.tunnel_b.spacing, top)
            || (has_cavern && !fits(cave.cavern.spacing, cavern_top))
        {
            // 自定义间距可能需要超过列缓冲区容量的格点，继续走单点采样。
            return None;
        }
        Some(Self {
            a: cave.tunnel_a.block3_span(seed, origin, top),
            b: cave.tunnel_b.block3_span(seed, origin, top),
            cavern: has_cavern.then(|| cave.cavern.block3_span(seed, origin, cavern_top)),
        })
    }

    pub(crate) fn column(&self, cave: &CaveStage, seed: i64, x: Coord, z: Coord) -> CaveColumn {
        let w = cave.tunnel_width;
        let a = self.a.column(x, z);
        let tunnels = (w > 0 && a.may_enter(1 - w, w - 1))
            .then(|| self.b.column(x, z))
            .filter(|b| b.may_enter(1 - w, w - 1))
            .map(|b| (a, b));
        let cavern = self
            .cavern
            .as_ref()
            .map(|field| field.column(x, z))
            .filter(|column| column.may_enter(CAVERN_FROM + 1, i64::MAX));
        // 谷壁判定的最大半宽为 6，且边界不在谷内。
        let ravine = cave.ravine_at(seed, x, z).filter(|r| r.off < 6);
        CaveColumn {
            tunnels,
            cavern,
            ravine,
            width: w,
        }
    }
}

pub(crate) struct CaveColumn {
    tunnels: Option<(Column3, Column3)>,
    cavern: Option<Column3>,
    ravine: Option<Ravine>,
    width: i64,
}

impl CaveColumn {
    pub(crate) fn is_empty(&self) -> bool {
        self.tunnels.is_none() && self.cavern.is_none() && self.ravine.is_none()
    }

    pub(crate) fn is_cave(&self, y: Coord) -> bool {
        self.tunnels
            .as_ref()
            .is_some_and(|(a, b)| a.at(y).abs() < self.width && b.at(y).abs() < self.width)
            || (y < CAVERN_TOP && self.cavern.as_ref().is_some_and(|c| c.at(y) > CAVERN_FROM))
            || self.ravine.as_ref().is_some_and(|r| r.contains(y))
    }
}
