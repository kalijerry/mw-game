use mw_hamlet::{
    block_at, in_clearing, landmarks, residents, silhouette_at, silhouette_cells, sites_in, Cell,
    CELL, RADIUS,
};
use mw_worldgen::terrain::LayeredTerrain;

fn sites() -> Vec<mw_hamlet::Site> {
    let r = 5 * CELL;
    sites_in(2026, &LayeredTerrain::default(), [-r, -r], [r, r])
}

#[test]
fn some_cells_get_a_village_and_it_stays_inside_the_cell() {
    let found = sites();
    assert!(found.len() > 5, "只找到 {} 座", found.len());
    assert_eq!(found, sites());
    for s in found {
        for (c, v) in [(s.cell[0], s.x), (s.cell[1], s.z)] {
            assert!(v - RADIUS >= c * CELL && v + RADIUS < (c + 1) * CELL);
        }
    }
}

#[test]
fn villagers_stand_on_grass_and_the_well_is_recognisable() {
    let s = sites()[0];
    for [x, y, z] in residents(&s) {
        assert_eq!(block_at(&s, x, y - 1, z), Some(Cell::Grass));
        for up in 0..2 {
            assert_eq!(block_at(&s, x, y + up, z), Some(Cell::Air));
        }
    }
    for ([x, y, z], cell) in landmarks(&s) {
        assert_eq!(block_at(&s, x, y, z), Some(cell));
    }
    assert_eq!(block_at(&s, s.x + RADIUS + 1, s.y, s.z), None);
}

#[test]
fn silhouette_matches_footprint_and_fills_houses() {
    let s = sites()[0];
    let cells = silhouette_cells(&s);
    assert!(!cells.is_empty());
    for ([x, y, z], cell) in &cells {
        assert!(in_clearing(&s, *x, *z));
        assert!((s.y - 3..=s.y + 5).contains(y));
        assert_ne!(*cell, Cell::Air);
        assert_eq!(silhouette_at(&s, *x, *y, *z), Some(*cell));
    }
    assert!(!in_clearing(&s, s.x + RADIUS + 1, s.z));
    // 屋子内部在真实布局里是空气，在远景轮廓里被填实成木板。
    assert_eq!(block_at(&s, s.x - 6, s.y + 2, s.z - 5), Some(Cell::Air));
    assert_eq!(
        silhouette_at(&s, s.x - 6, s.y + 2, s.z - 5),
        Some(Cell::Planks)
    );
}
