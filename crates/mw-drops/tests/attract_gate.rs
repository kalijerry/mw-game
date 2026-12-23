//! 装不下时不吸附（#3232），以及按空间拾取不串到别的空间。

use mw_coord::Coord;
use mw_drops::{DropLocation, Drops, Field};

const DT: f32 = 1.0 / 60.0;

struct Flat;

impl Field for Flat {
    fn solid(&self, c: [Coord; 3]) -> bool {
        c[1] < 0
    }
    fn wet(&self, _: [Coord; 3]) -> bool {
        false
    }
    fn flow(&self, _: [Coord; 3]) -> [f32; 2] {
        [0.0; 2]
    }
}

#[test]
fn a_full_bag_does_not_hover_a_nearby_drop() {
    let loc = DropLocation::overworld();
    let player = [0.5, 0.825, 0.5];
    let mut d = Drops::new();
    d.spawn([1.5, 0.125, 0.5], [0.0; 3], 1, 1, 0.0);
    let mut ys = Vec::new();
    for _ in 0..120 {
        d.attract_in(&loc, player, DT, &|_, _, _| false);
        d.tick(DT, &Flat, &|_| 64);
        ys.push(d.iter().next().unwrap().pos[1]);
    }
    let low = ys.iter().copied().fold(f64::INFINITY, f64::min);
    let high = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    assert!(high - low < 0.01, "不应悬停抖动：[{low}, {high}]");
    let rest = d.iter().next().unwrap();
    assert!((rest.pos[0] - 1.5).abs() < 1e-6, "{:?}", rest.pos);
    assert!((rest.pos[1] - 0.125).abs() < 0.03, "{:?}", rest.pos);
    assert!(rest.vel.iter().all(|v| v.abs() < 0.05), "{:?}", rest.vel);

    d.attract_in(&loc, player, DT, &|_, _, _| true);
    assert!(d.iter().next().unwrap().pos[0] < 1.5, "有空位时照常拉近");
}

#[test]
fn collecting_in_one_space_leaves_the_others_alone() {
    let [one, two] = [1, 2].map(|id| DropLocation::in_space("base:overworld", id));
    let at = [0.5, 1.0, 0.5];
    let mut d = Drops::new();
    d.spawn_with_in(one.clone(), at, [0.0; 3], 7, 0, 3, 0.0);
    d.spawn_with_in(two.clone(), at, [0.0; 3], 7, 0, 4, 0.0);
    let got = d.collect_in(&one, at, DT, &mut |_, _| 0);
    assert_eq!(got, vec![(7, 3)]);
    let left: Vec<_> = d
        .iter()
        .map(|it| (it.count, d.location_of(it.id)))
        .collect();
    assert_eq!(left, vec![(4, two)]);
}
