use mw_radio::{line_cells, solve, Antenna, Band, Payload, Size};

fn ant(x: i64, band: Band, channel: u8) -> Antenna {
    Antenna {
        at: [x, 80, 0],
        band,
        size: Size::Whip,
        channel,
    }
}

fn clear(_: usize, _: usize) -> Option<u32> {
    Some(0)
}

#[test]
fn a_relay_extends_the_reach_and_a_dish_needs_fewer() {
    let far = [ant(0, Band::High, 0), ant(300, Band::High, 1)];
    assert!(!solve(&far, &[0], clear).contains_key(&1));
    let relayed = [far[0], far[1], ant(150, Band::High, 2)];
    assert_eq!(solve(&relayed, &[0], clear)[&1], Payload::Survey);
    let mut dishes = far;
    dishes.iter_mut().for_each(|a| a.size = Size::Dish);
    assert_eq!(solve(&dishes, &[0], clear)[&1], Payload::Survey);
}

#[test]
fn hills_stop_high_bands_but_not_low() {
    let hill = |_: usize, _: usize| Some(20);
    let high = [ant(0, Band::High, 0), ant(100, Band::High, 1)];
    let low = [ant(0, Band::Low, 0), ant(100, Band::Low, 1)];
    assert!(!solve(&high, &[0], hill).contains_key(&1));
    assert_eq!(solve(&low, &[0], hill)[&1], Payload::Telemetry);
    let unsurveyed = |_: usize, _: usize| None;
    assert!(!solve(&low, &[0], unsurveyed).contains_key(&1));
}

#[test]
fn close_towers_on_one_channel_jam_each_other() {
    let same = [ant(0, Band::Mid, 0), ant(40, Band::Mid, 0)];
    assert!(solve(&same, &[0], clear).is_empty());
    let split = [ant(0, Band::Mid, 0), ant(40, Band::Mid, 1)];
    assert_eq!(solve(&split, &[0], clear)[&1], Payload::Command);
}

#[test]
fn the_line_is_the_same_both_ways() {
    let (a, b) = ([0, 0, 0], [7, 3, -5]);
    let there: Vec<_> = line_cells(a, b).collect();
    assert_eq!(there, line_cells(b, a).collect::<Vec<_>>());
    assert_eq!(there.len(), 6);
}
