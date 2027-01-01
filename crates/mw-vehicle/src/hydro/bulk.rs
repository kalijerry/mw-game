//! 浮力按块汇总：实心格和舱室空格的缓存。整组没顶一次算完，整组出水跳过，只对水线附近逐格。
//!
//! 整组没顶时排水量和浮心与逐格累加一致（只差浮点舍入）。吃水和干舷仍取逐格的极值，
//! 只有可能刷新极值的组才进去扫一遍。
use super::buoyancy::Total;
use super::tree::{Node, Sum, Tree, BULK_OVER};
use crate::body::Frame;
use crate::flood::Hold;
use crate::hydro_geom::HydroCell;
use rapier3d::prelude::Vector;

/// 极值差在这以内就不用再扫。
const CLOSE: f32 = 1e-4;

/// 同一个舱壁归属下的实心格合计。
#[cfg_attr(test, derive(Debug, PartialEq))]
struct Share {
    hold: u32,
    count: f32,
    count_at: Vector,
    volume: f32,
    volume_at: Vector,
}

#[derive(Default)]
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(crate) struct Solids {
    shares: Vec<Share>,
    /// 舱壁格中心的包围盒，算干舷用。
    walls: Option<(Vector, Vector)>,
}

impl Sum<HydroCell> for Solids {
    fn add(&mut self, c: &HydroCell) {
        let hold = if c.hull_wall { c.wall_hold } else { u32::MAX };
        let i = match self.shares.iter().position(|s| s.hold == hold) {
            Some(i) => i,
            None => {
                self.shares.push(Share {
                    hold,
                    count: 0.0,
                    count_at: Vector::ZERO,
                    volume: 0.0,
                    volume_at: Vector::ZERO,
                });
                self.shares.len() - 1
            }
        };
        let s = &mut self.shares[i];
        s.count += 1.0;
        s.count_at += c.at;
        s.volume += c.volume_fraction;
        s.volume_at += c.at * c.volume_fraction;
        if c.hull_wall {
            let (lo, hi) = self.walls.unwrap_or((c.at, c.at));
            self.walls = Some((lo.min(c.at), hi.max(c.at)));
        }
    }
}

#[derive(Default)]
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(crate) struct Air {
    count: f32,
    at: Vector,
}

impl Sum<Vector> for Air {
    fn add(&mut self, p: &Vector) {
        self.count += 1.0;
        self.at += *p;
    }
}

/// 浮力用的格子缓存。
#[derive(Default)]
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(crate) enum HydroCells {
    /// 还没建。
    #[default]
    None,
    /// 小载具：逐格算。
    Each(Vec<HydroCell>),
    /// 大载具：实心格一棵，每个非气室舱一棵（次序同舱室列表）。
    Bulk {
        solids: Tree<HydroCell, Solids>,
        rooms: Vec<Tree<Vector, Air>>,
    },
}

impl HydroCells {
    /// 舱室列表变了要重建。
    pub fn new(cells: Vec<HydroCell>, holds: &[Hold]) -> Self {
        let air: usize = holds.iter().filter(|h| !h.gas).map(|h| h.cells.len()).sum();
        if cells.len() + air <= BULK_OVER {
            return Self::Each(cells);
        }
        Self::bulk(cells, holds)
    }

    /// 不论大小都分组。
    pub(super) fn bulk(cells: Vec<HydroCell>, holds: &[Hold]) -> Self {
        Self::Bulk {
            solids: Tree::new(cells, |c| c.at),
            rooms: holds
                .iter()
                .filter(|h| !h.gas)
                .map(|h| Tree::new(h.cells.clone(), |p| *p))
                .collect(),
        }
    }
}

/// 累加全部实心格。
pub(super) fn solids(f: &Frame, tree: &Tree<HydroCell, Solids>, total: &mut Total) {
    let ext = total.bound(f);
    // 两个回调都要改合计，用 RefCell 轮流借。
    let total = std::cell::RefCell::new(total);
    tree.walk(
        f,
        |node, level| {
            let (min, max) = node.depths(f, level);
            let total = &mut **total.borrow_mut();
            if max <= -ext {
                dry_walls(f, tree, node, level, total);
                true
            } else if min >= ext + 0.02 {
                wet(f, tree, node, level, max, total);
                true
            } else {
                false
            }
        },
        |c, level| {
            let p = f.out(c.at);
            total.borrow_mut().solid(f, c, p, level.level(f, p));
        },
    );
}

fn dry_walls(
    f: &Frame,
    tree: &Tree<HydroCell, Solids>,
    node: &Node<Solids>,
    level: super::tree::Level,
    total: &mut Total,
) {
    let Some((lo, hi)) = node.sum.walls else {
        return;
    };
    let max = level.range(f, lo, hi).1;
    if total.has_openings || !max.is_finite() || total.ext - max >= total.freeboard - CLOSE {
        return;
    }
    for c in tree.items[node.items.clone()]
        .iter()
        .filter(|c| c.hull_wall)
    {
        let d = level.depth(f, f.out(c.at));
        total.freeboard = total.freeboard.min(total.ext - d);
    }
}

fn wet(
    f: &Frame,
    tree: &Tree<HydroCell, Solids>,
    node: &Node<Solids>,
    level: super::tree::Level,
    max: f32,
    total: &mut Total,
) {
    for s in &node.sum.shares {
        let dry = total.wall_dry(s.hold);
        let volume = dry * s.count + (1.0 - dry) * s.volume;
        if volume > 0.0 {
            let at = (s.count_at * dry + s.volume_at * (1.0 - dry)) / volume;
            total.add(volume, f.out(at));
        }
    }
    if max + total.ext > total.draft + CLOSE {
        let waves = f.water().waves.as_ref();
        for c in &tree.items[node.items.clone()] {
            let p = f.out(c.at);
            if let (Some(w), super::tree::Level::At(h)) = (waves, level) {
                // 同组中只有接近船底的点有机会刷新吃水极值。
                if (h - p.y) * f.water().normal.y + w.amplitude() as f32 + total.ext <= total.draft
                {
                    continue;
                }
            }
            let d = level.depth(f, p);
            total.draft = total.draft.max(d + total.ext);
        }
    }
}

/// 累加一个舱的空格，返回没在水下的体积。
pub(super) fn room(f: &Frame, tree: &Tree<Vector, Air>, total: &mut Total) -> f32 {
    let ext = total.bound(f);
    let state = std::cell::RefCell::new((total, 0.0f32));
    tree.walk(
        f,
        |node, level| {
            let (min, max) = node.depths(f, level);
            if max <= -ext {
                return true;
            }
            if min < ext + 0.02 {
                return false;
            }
            let (total, sub) = &mut *state.borrow_mut();
            let air = &node.sum;
            total.add(air.count, f.out(air.at / air.count));
            *sub += air.count;
            true
        },
        |&at, level| {
            let p = f.out(at);
            let (total, sub) = &mut *state.borrow_mut();
            *sub += total.room(f, at, p, level.level(f, p));
        },
    );
    state.into_inner().1
}
