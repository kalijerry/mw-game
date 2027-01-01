//! 同刻接触分摊冲量，按撞击格韧性决定整簇落定或沿断点重新提取连通段。
use super::{Cell, CollapseBody, Motion, Stop};
use crate::Catalog;
use mw_world::{BlockAccess, BlockId, BlockPos, Coord, Face, AIR};

/// 结构刚体的首次撞击事件。仅表示物理结果，地形与物品结算由宿主处理。
#[derive(Clone, Debug, PartialEq)]
pub struct CollapseImpact {
    /// 承受相对韧性最大冲击的格子所撞到的地形。
    pub obstacle: BlockPos,
    /// 各接触点的法向冲量之和。
    pub impulse: f64,
    /// 超过韧性时给出断裂的原世界格，单格簇也能断裂。
    pub fracture: Option<BlockPos>,
    /// 所有原格及其方块。断裂时首段为撞碎的格，其余各段为仍然连通的部分。
    pub segments: Vec<Vec<(BlockPos, BlockId)>>,
    /// 仅整簇对齐且落点全为空气时给出拟议写入。提交前仍须核对占用与权限。
    pub landing: Option<Vec<(BlockPos, BlockId)>>,
}

pub(super) struct Contacts {
    pub progress: f64,
    sum: f64,
    squares: f64,
    critical: f64,
    obstacle: BlockPos,
    index: usize,
}

impl CollapseBody {
    pub(super) fn contact(
        &self,
        hit: &mut Option<Contacts>,
        catalog: &Catalog,
        obstacle: BlockPos,
        index: usize,
        (progress, arm): (f64, f64),
    ) {
        const EPS: f64 = 1e-10;
        let toughness = catalog
            .cell(self.cells[index].1)
            .map_or(0.0, |c| f64::from(c.toughness));
        let critical = arm / toughness.max(f64::EPSILON);
        if let Some(c) = hit {
            if progress > c.progress + EPS {
                return;
            }
            if progress >= c.progress - EPS {
                c.sum += arm;
                c.squares += arm * arm;
                if critical > c.critical {
                    c.critical = critical;
                    c.obstacle = obstacle;
                    c.index = index;
                }
                return;
            }
        }
        *hit = Some(Contacts {
            progress,
            sum: arm,
            squares: arm * arm,
            critical,
            obstacle,
            index,
        });
    }

    pub(super) fn impact<W: BlockAccess + ?Sized>(
        &self,
        world: &W,
        contacts: Contacts,
        momentum: f64,
        next: Motion,
    ) -> Result<CollapseImpact, Stop> {
        // 各点冲量正比于其闭合速度，满足 Σ Jᵢrᵢ = Iω；纯平移时令所有 rᵢ = 1。
        let factor = momentum / contacts.squares;
        let broken = factor * contacts.critical > 1.0;
        let mut landing = None;
        let segments = if broken {
            split(&self.cells, contacts.index)
        } else {
            if (self.hinge.is_none() || next.tilt == 1.0) && next.fallen.fract() == 0.0 {
                let mut cells = Vec::with_capacity(self.cells.len());
                for &(p, block) in &self.cells {
                    let at = self.aligned(p, next.fallen as Coord)?;
                    if world.real_block(at).ok_or(Stop::Unloaded(at))? != AIR {
                        break;
                    }
                    cells.push((at, block));
                }
                if cells.len() == self.cells.len() {
                    landing = Some(cells);
                }
            }
            vec![self.cells.clone()]
        };
        Ok(CollapseImpact {
            obstacle: contacts.obstacle,
            impulse: factor * contacts.sum,
            fracture: broken.then_some(self.cells[contacts.index].0),
            segments,
            landing,
        })
    }
}

pub(super) fn connected(cells: &[Cell]) -> bool {
    let mut seen = vec![false; cells.len()];
    let mut queue = Vec::with_capacity(cells.len());
    visit(cells, 0, &mut seen, &mut queue);
    queue.len() == cells.len()
}

fn split(cells: &[Cell], broken: usize) -> Vec<Vec<Cell>> {
    let mut seen = vec![false; cells.len()];
    seen[broken] = true;
    let mut out = vec![vec![cells[broken]]];
    let mut queue = Vec::new();
    for i in 0..cells.len() {
        if !seen[i] {
            visit(cells, i, &mut seen, &mut queue);
            out.push(queue.iter().map(|&j| cells[j]).collect());
        }
    }
    out
}

fn visit(cells: &[Cell], start: usize, seen: &mut [bool], queue: &mut Vec<usize>) {
    queue.clear();
    queue.push(start);
    seen[start] = true;
    let mut cursor = 0;
    while cursor < queue.len() {
        let p = cells[queue[cursor]].0;
        cursor += 1;
        for face in Face::ALL {
            if let Ok(i) = cells.binary_search_by_key(&p.neighbor(face), |c| c.0) {
                if !seen[i] {
                    seen[i] = true;
                    queue.push(i);
                }
            }
        }
    }
}
