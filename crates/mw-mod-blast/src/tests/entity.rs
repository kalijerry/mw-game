use super::*;
use crate::Exposure;

#[test]
fn entities_are_hit_once_harder_up_close_and_pushed_away() {
    let mut land = Land::new(32);
    land.charge(&[[0; 3]]);
    let mut s = fire(&land, &[[0; 3]]);
    land.step(&mut s, STEP_MS);
    let hit = |p: Pos| s.expose(&mut Exposure::default(), p);
    let (near, far) = (hit([2, 0, 0]).unwrap(), hit([5, 0, 0]).unwrap());
    assert!(near.force > far.force);
    assert!(near.push[0] > 0 && near.push[2] == 0);
    assert!(hit([-3, 0, 0]).unwrap().push[0] < 0);
    assert_eq!(hit([20, 0, 0]), None);

    let mut e = Exposure::default();
    assert!(s.expose(&mut e, [2, 0, 0]).is_some());
    assert_eq!(s.expose(&mut e, [2, 0, 0]), None, "同一下不算两次");
    // 事后走进弹坑不受伤。
    let mut late = Exposure::default();
    assert_eq!(s.expose(&mut late, [20, 0, 0]), None);
    assert_eq!(s.expose(&mut late, [1, 0, 0]), None);
}

/// 一次推进走完好几步，中途传完的波也要算到。
#[test]
fn a_wave_that_fades_inside_one_advance_still_hurts() {
    let mut land = Land::new(32);
    land.charge(&[[0; 3]]);
    let mut s = fire(&land, &[[0; 3]]);
    s.advance(&land, 4 * STEP_MS);
    assert!(s.wave.is_none());
    assert!(s.expose(&mut Exposure::default(), [3, 0, 0]).is_some());
    s.advance(&land, 5 * STEP_MS);
    assert_eq!(s.expose(&mut Exposure::default(), [3, 0, 0]), None);
}
