//! 光路规则的手算用例。

use mw_optics::{Band, Cell, Element, Heading, Job, Layout, Reading, Verdict};

const EAST: Heading = Heading::East;

fn at(x: i64, z: i64) -> Cell {
    [x, 1, z]
}

fn layout(elements: &[(Cell, Element)]) -> Layout {
    Layout {
        elements: elements.iter().copied().collect(),
        ..Layout::default()
    }
}

fn open(_: Cell) -> bool {
    false
}

fn lit(band: Band, strength: u32, quality: u32) -> Verdict {
    Verdict::Lit(Reading {
        band,
        strength,
        quality,
    })
}

#[test]
fn a_mirror_turns_the_beam_and_costs_a_tenth() {
    let l = layout(&[
        (at(0, 0), Element::Laser(Band::Gas, EAST)),
        (at(3, 0), Element::Mirror(Band::Gas, Heading::South)),
        (at(3, 4), Element::Station(Job::Cut)),
    ]);
    assert_eq!(
        l.solve(&open).stations[&at(3, 4)],
        lit(Band::Gas, 1080, 100)
    );
}

#[test]
fn a_wall_or_the_wrong_mirror_leaves_the_station_dark() {
    let mut l = layout(&[
        (at(0, 0), Element::Laser(Band::Gas, EAST)),
        (at(5, 0), Element::Station(Job::Cut)),
    ]);
    let wall = |c: Cell| c == at(2, 0);
    assert_eq!(l.solve(&wall).stations[&at(5, 0)], Verdict::Dark);
    l.elements
        .insert(at(2, 0), Element::Mirror(Band::Diode, EAST));
    assert_eq!(l.solve(&open).stations[&at(5, 0)], Verdict::Dark);
}

#[test]
fn splitting_feeds_two_stations_but_leaves_less_for_each() {
    let l = layout(&[
        (at(0, 0), Element::Laser(Band::Crystal, EAST)),
        (at(2, 0), Element::Splitter(Band::Crystal, Heading::South)),
        (at(4, 0), Element::Station(Job::Weld)),
        (at(2, 3), Element::Station(Job::Cut)),
    ]);
    let s = l.solve(&open).stations;
    assert_eq!(s[&at(4, 0)], lit(Band::Crystal, 360, 100));
    assert_eq!(s[&at(2, 3)], Verdict::Weak);
}

#[test]
fn the_wrong_laser_still_works_at_lower_precision_if_strong_enough() {
    let cut = |band| {
        let l = layout(&[
            (at(0, 0), Element::Laser(band, EAST)),
            (at(4, 0), Element::Station(Job::Cut)),
        ]);
        l.solve(&open).stations[&at(4, 0)]
    };
    assert_eq!(cut(Band::Gas), lit(Band::Gas, 1200, 100));
    assert_eq!(cut(Band::Crystal), lit(Band::Crystal, 800, 70));
    assert_eq!(cut(Band::Diode), Verdict::Weak);
}

/// 同一套件两种摆法：破碎机挨着工位就掉精度，拉开距离或垫地基才是满的。
#[test]
fn a_crusher_next_door_costs_precision_until_moved_or_isolated() {
    let mut l = layout(&[
        (at(0, 0), Element::Laser(Band::Diode, EAST)),
        (at(12, 0), Element::Station(Job::Mark)),
    ]);
    l.shakers.insert(at(12, 3));
    let station = |l: &Layout| l.solve(&open).stations[&at(12, 0)];
    assert_eq!(station(&l), lit(Band::Diode, 500, 85));
    l.pads.insert([12, 0, 0]);
    assert_eq!(station(&l), lit(Band::Diode, 500, 100));
    l.pads.clear();
    l.shakers = [at(12, 5)].into();
    assert_eq!(station(&l), lit(Band::Diode, 500, 100));
}

#[test]
fn mirrors_in_a_ring_end_the_trace() {
    let mirror = |to| Element::Mirror(Band::Gas, to);
    let l = layout(&[
        (at(0, 0), Element::Laser(Band::Gas, EAST)),
        (at(2, 0), mirror(Heading::South)),
        (at(2, 2), mirror(Heading::West)),
        (at(1, 2), mirror(Heading::North)),
        (at(1, 0), mirror(EAST)),
    ]);
    assert!(l.solve(&open).stations.is_empty());
}
