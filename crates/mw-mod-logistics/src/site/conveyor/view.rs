//! 画面用：带上和爪里的货现在在哪。

use super::Conveyor;
use crate::site::pipes::CargoPlace;
use mw_logistics::conveyor::{Cell, Cells, PERIOD_MS};
use mw_world::{BlockPos, Coord};

fn arr(p: BlockPos) -> [Coord; 3] {
    [p.x, p.y, p.z]
}

/// 前面的位子是不是肯定进不去。到头交给存储的那一下看不出来，按能走画。
fn stuck(cells: &Cells, pos: BlockPos, cell: &Cell) -> bool {
    let front = cell.front(pos);
    cells
        .get(&front)
        .is_some_and(|n| n.arm || n.front(front) == pos || n.slots[0].is_some())
}

impl Conveyor {
    /// 所有在带上和爪里的货，按时刻 `now_ms` 画在周期中的位置。
    pub fn cargo_places(&self, now_ms: u64) -> Vec<CargoPlace> {
        let set = self.read();
        let part = (now_ms % PERIOD_MS) as u32;
        let along = |span: u32| part * span / PERIOD_MS as u32;
        let mut out = Vec::new();
        for (&pos, cell) in &set.cells {
            let moving = set.moving.contains(&pos);
            let blocked = stuck(&set.cells, pos, cell);
            for (i, slot) in cell.slots.iter().enumerate() {
                let Some(item) = *slot else { continue };
                let goes = moving
                    && if cell.arm || i == 1 {
                        !blocked
                    } else {
                        cell.slots[1].is_none() || !blocked
                    };
                // 带上每个位子走半格；爪里的货一个周期从身后送到身前。
                let (start, span) = match (cell.arm, i) {
                    (true, _) => (0, 1000),
                    (false, 0) => (0, 500),
                    (false, _) => (500, 500),
                };
                out.push(CargoPlace {
                    cell: arr(pos),
                    from: Some(arr(cell.back(pos))),
                    to: Some(arr(cell.front(pos))),
                    permille: start + if goes { along(span) } else { span * 4 / 5 },
                    rate: if goes {
                        span * 1000 / PERIOD_MS as u32
                    } else {
                        0
                    },
                    item,
                    count: 1,
                });
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_machine::Factory;

    #[test]
    fn arm_cargo_moves_across_its_cell_and_stalls_when_unpowered_or_blocked() {
        use mw_machine::Plant;
        use mw_power::{FlowAllocator, Grid, GridSpec};
        let grid = Grid::new(GridSpec {
            nodes: 0,
            links: vec![],
            sources: vec![],
            stores: vec![],
        });
        let mut factory = Factory::new(Plant::new(grid, Box::new(FlowAllocator)));
        let conv = Conveyor::new(&mut factory, 8);
        let arm_pos = BlockPos::new(10, 2, -4);
        let mut arm = Cell::new(true, [1, 0, 0]);
        arm.slots[0] = Some(5);
        {
            let mut set = conv.write();
            set.cells.insert(arm_pos, arm);
            set.moving.insert(arm_pos);
        }

        let start = conv.cargo_places(PERIOD_MS);
        assert_eq!(start.len(), 1);
        assert_eq!(start[0].cell, [10, 2, -4]);
        assert_eq!(start[0].from, Some([9, 2, -4]));
        assert_eq!(start[0].to, Some([11, 2, -4]));
        assert_eq!(start[0].permille, 0);
        assert_eq!(start[0].rate, 2500);
        assert_eq!(start[0].item, 5);
        assert_eq!(start[0].count, 1);

        let mid = conv.cargo_places(PERIOD_MS + PERIOD_MS / 2);
        assert_eq!(mid[0].permille, 500);
        let late = conv.cargo_places(PERIOD_MS + PERIOD_MS * 3 / 4);
        assert_eq!(late[0].permille, 750);

        conv.write().moving.clear();
        let paused = conv.cargo_places(PERIOD_MS + PERIOD_MS / 4);
        assert_eq!(paused[0].permille, 800);
        assert_eq!(paused[0].rate, 0);

        {
            let mut set = conv.write();
            set.moving.insert(arm_pos);
            let mut belt = Cell::new(false, [1, 0, 0]);
            belt.slots[0] = Some(3);
            set.cells.insert(arm_pos.offset([1, 0, 0]), belt);
        }
        let blocked: Vec<_> = conv
            .cargo_places(PERIOD_MS + 100)
            .into_iter()
            .filter(|p| p.cell == [10, 2, -4])
            .collect();
        assert_eq!(blocked.len(), 1);
        assert_eq!(blocked[0].permille, 800);
        assert_eq!(blocked[0].rate, 0);
    }
}
