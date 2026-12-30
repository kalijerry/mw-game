//! 重力方块遇水转化时，检查六个相接面是否通到水。

use crate::cells::{Cells, Pos};
use crate::fall::key;
use crate::waiting::Waiting;
use mw_world::fluid_def::FluidClass;
use mw_world::{BlockId, BlockPos, ChunkPos, Face, CHUNK_SIZE};

pub(crate) fn product(cells: &Cells, pos: BlockPos, target: Option<BlockId>) -> Option<BlockId> {
    target.filter(|_| {
        Face::ALL
            .into_iter()
            .any(|face| water_reaches(cells, pos.neighbor(face), face.opposite()))
    })
}

fn water_reaches(cells: &Cells, water: BlockPos, toward_powder: Face) -> bool {
    let Some(fluid) = cells.fluid_at(water) else {
        return false;
    };
    cells
        .reg()
        .fluid_kind(fluid.kind)
        .is_some_and(|kind| kind.class == FluidClass::Water)
        && cells.fluid_passes(water, toward_powder.normal())
}

/// 区块载入补查六道接缝，只把确实接触到水的方块交给现有支撑队列复核。
pub(crate) fn enqueue_chunk_seams(
    support: &mut Waiting,
    cells: &Cells,
    chunk: Pos,
    include_fresh_powder: bool,
) {
    let home = ChunkPos::new(chunk[0], chunk[1], chunk[2]);
    let reactive = |id| cells.water_contact_product(id).is_some();
    let home_has_powder = include_fresh_powder && cells.chunk_may_have(chunk, reactive);
    for face in Face::ALL {
        let neighbor = home.neighbor(face);
        if cells.block(neighbor.origin()).is_none() {
            continue;
        }
        let neighbor_has_powder =
            cells.chunk_may_have([neighbor.x, neighbor.y, neighbor.z], reactive);
        if !home_has_powder && !neighbor_has_powder {
            continue;
        }

        let (normal, u, v) = face.axes();
        let corner = home
            .origin()
            .offset(normal.map(|n| n.max(0) * (CHUNK_SIZE - 1)));
        let mut enqueue = |powder, water, toward_powder| {
            if cells.block(powder).is_some_and(reactive)
                && water_reaches(cells, water, toward_powder)
            {
                support.insert(key(powder));
            }
        };
        let toward_inside = face.opposite();
        for row in 0..CHUNK_SIZE {
            for col in 0..CHUNK_SIZE {
                let inside = corner.offset([0, 1, 2].map(|axis| u[axis] * col + v[axis] * row));
                let outside = inside.offset(normal);
                if neighbor_has_powder {
                    enqueue(outside, inside, face);
                }
                if home_has_powder {
                    enqueue(inside, outside, toward_inside);
                }
            }
        }
    }
}
