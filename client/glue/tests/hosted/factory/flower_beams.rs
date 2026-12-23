//! 光束传能：发生器经两座中继给析谐炉供电，挡住光路就断，挪开恢复。
use super::flower_kit::{act, fill_box, give, row, INSERT};
use crate::kit::{fill, run_ms};
use crate::world;

#[test]
fn power_crosses_a_gap_on_a_clear_line_only() {
    let mut w = world(946);
    let b = &mut w.bench;
    fill_box(b, [-5, 5], [-1, -1], [-2, -1], "base:stone");
    fill_box(b, [-5, 5], [0, 1], [-2, -1], "base:air");
    // 沿 +x：秸秆炉、中继、四格空、中继、线缆、析谐炉。
    let spot = |x: i32| [x - 4, 0, -2];
    let along = |b: &mw_net_glue::Stepper, x: i32| b.at(x - 4, 0, -2);
    let chest = b.at(-4, 0, -1);
    b.set([-4, 0, -1], "base:chest").unwrap();
    fill(b, chest, "straw", 64);
    for (x, name) in [
        (0, "base:chaff_burner"),
        (1, "base:beam_relay"),
        (6, "base:beam_relay"),
        (7, "base:cable"),
        (8, "base:essence_furnace"),
    ] {
        b.set(spot(x), name).unwrap();
    }
    let (first, furnace) = (along(b, 1), along(b, 8));
    run_ms(b, 5000);
    assert_eq!(row(b, first, "beam_link").as_deref(), Some("5"));
    b.beats_until("光束下发", 100, |b| !b.game.spectacles().0.is_empty())
        .unwrap();
    let (beams, _) = b.game.spectacles();
    assert_eq!(beams.len(), 1, "接通的一段画一道光束");

    give(b, "log", 20);
    b.set(spot(3), "base:stone").unwrap();
    run_ms(b, 3000);
    act(b, furnace, INSERT, "log", 3);
    run_ms(b, 8000);
    assert_eq!(row(b, first, "beam_link").as_deref(), Some("beam_open"));
    assert_eq!(row(b, furnace, "furnace").as_deref(), Some("no_power"));

    b.set(spot(3), "base:air").unwrap();
    run_ms(b, 30_000);
    assert_eq!(row(b, furnace, "furnace").as_deref(), Some("idle"));
}
