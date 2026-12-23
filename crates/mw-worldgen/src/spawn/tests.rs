use super::*;

#[test]
fn candidate_order_matches_design() {
    let c = candidates(&SpawnPreset::default());
    assert_eq!(c.len(), 81);
    assert_eq!(c[..2], [(0, 0), (-64, -64)]);
    assert_eq!(c[2], (0, -64));
    assert_eq!(c[3], (64, -64));
    assert_eq!(c[4], (64, 0));
    assert_eq!(c[8], (-64, 0));
    let mut s = c.clone();
    s.sort();
    s.dedup();
    assert_eq!(s.len(), 81);
    assert_eq!(c[80], (-256, -192));
}
