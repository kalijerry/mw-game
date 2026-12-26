use super::{pillar_clear_cells, pillar_hazard, pillar_head_ceiling};
use glam::Vec3;
use mw_world::BlockPos;

#[test]
fn pillar_helpers_detect_burial_and_neighbor_ceiling() {
    assert!(!pillar_hazard(false, false, false, false, 70.2, 70.0));
    assert!(pillar_hazard(true, true, false, false, 70.12, 70.0));
    assert!(pillar_hazard(false, false, true, false, 70.5, 70.0));
    assert!(pillar_head_ceiling(77.0, 77.20));
    assert!(!pillar_head_ceiling(77.0, 78.20));
    let cells = pillar_clear_cells(Vec3::new(3.38, 77.0, -147.86), BlockPos::new(3, 77, -148));
    assert!(cells.contains(&BlockPos::new(3, 79, -149)));
}
