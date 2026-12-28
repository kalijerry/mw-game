//! 画面用：哪些流体管格里有液体、从哪头到哪头、是不是在流。

use super::FluidPipes;
use mw_world::BlockPos;
use std::collections::BTreeMap;

/// 一格有液体的管。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlowPlace {
    /// 管格。
    pub cell: BlockPos,
    /// 上游的相邻格；线头是供液的机器或储罐。
    pub from: Option<BlockPos>,
    /// 下游的相邻格；线尾是收液的机器或储罐。
    pub to: Option<BlockPos>,
    /// 流体编号。
    pub fluid: u32,
    /// 在流。
    pub flowing: bool,
}

impl FluidPipes {
    /// 现在有液体或刚送过一批的管格，按坐标排；几条线共用的格子取在流的那条。
    pub fn flow_places(&self) -> Vec<FlowPlace> {
        let mut links = self.links.write().unwrap_or_else(|e| e.into_inner());
        // 休眠的线平时不走时钟，先补齐，不然停了的线还当在流。
        links.materialize();
        let mut out = BTreeMap::new();
        for (run, link) in self.runs.iter().zip(&links.fluids) {
            let pulse = link.line.flowing();
            let Some(fluid) = link.line.fluid().or(pulse) else {
                continue;
            };
            let flowing = pulse.is_some();
            let cells = &run.chain.cells;
            for (i, (&cell, &volume)) in cells.iter().zip(link.line.volumes()).enumerate() {
                if volume == 0 && !flowing {
                    continue;
                }
                let place = FlowPlace {
                    cell,
                    from: Some(i.checked_sub(1).map_or(run.chain.source, |j| cells[j])),
                    to: Some(cells.get(i + 1).copied().unwrap_or(run.chain.target)),
                    fluid,
                    flowing,
                };
                let kept = out.entry(cell).or_insert(place);
                if flowing && !kept.flowing {
                    *kept = place;
                }
            }
        }
        out.into_values().collect()
    }
}
