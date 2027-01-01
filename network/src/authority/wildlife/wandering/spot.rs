//! 商队落脚处：在规划格附近找干地，水面、半空和没载入的地方都不算。

use mw_behavior::{standable_feet, Cells};
use mw_coord::{coord, Coord};

/// 从玩家脚位往上、往下各找多少格。
const ABOVE: i32 = 8;
const BELOW: i32 = 48;
/// 离规划格最多挪多少格。
const REACH: i32 = 8;

/// `cell` 这一列最高的那块干地的脚位格；最上面是水、没载入或找不到地面都算没有。
fn dry_column(cells: &Cells<'_>, cell: [Coord; 3]) -> Option<[Coord; 3]> {
    let [x, y, z] = cell;
    for h in (-BELOW..=ABOVE).rev() {
        let at = y.saturating_add(coord(h));
        let here = cells([x, at, z])?;
        if here.liquid {
            return None;
        }
        if here.solid {
            // 顶上两格要空着才站得下。
            let above = at.saturating_add(coord(1));
            return standable_feet(cells, x, z, above, 0);
        }
    }
    None
}

/// 从 `want` 起由近到远找一处能站的干地。
pub(super) fn dry_spot(cells: &Cells<'_>, want: [Coord; 3]) -> Option<[Coord; 3]> {
    (0..=REACH).find_map(|r| {
        (-r..=r)
            .flat_map(|a| [[a, -r], [a, r], [-r, a], [r, a]])
            .find_map(|[dx, dz]| {
                let x = want[0].saturating_add(coord(dx));
                let z = want[2].saturating_add(coord(dz));
                dry_column(cells, [x, want[1], z])
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_behavior::Cell;

    /// 高度 0 以下实心；`x < edge` 的地方地面上盖一格水。
    fn shore(edge: Coord) -> impl Fn([Coord; 3]) -> Option<Cell> {
        move |[x, y, _]| {
            let water = x < edge && y == coord(0);
            Some(Cell::whole(y < coord(0), water))
        }
    }

    #[test]
    fn a_flying_player_gets_the_caravan_on_the_ground() {
        let land = shore(coord(-100));
        let want = [coord(3), coord(30), coord(3)];
        assert_eq!(dry_spot(&land, want), Some([coord(3), coord(0), coord(3)]));
    }

    #[test]
    fn open_water_moves_to_the_shore_or_gives_up() {
        let near = shore(coord(3));
        let found = dry_spot(&near, [coord(0), coord(1), coord(0)]).unwrap();
        assert_eq!((found[0], found[1]), (coord(3), coord(0)));
        let sea = shore(coord(100));
        assert_eq!(dry_spot(&sea, [coord(0), coord(1), coord(0)]), None);
    }
}
