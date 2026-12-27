//! 断电：退料、泄压、三次停机等复位，和场缓冲器撑过去。

use super::*;

#[test]
fn losing_power_returns_the_charge_and_three_collapses_wait_for_a_reset() {
    let mut r = Rig::with_pairs(1);
    r.charge(Grade::One, 1);
    r.load(GRAVITY_RINGS[0], 2);
    r.run(10_000);
    assert_eq!(r.held("compressed_ash"), 0);
    r.power(0);
    r.run(4_000);
    let hurt = r.read();
    assert!(
        matches!(hurt.press.phase, Phase::Venting { .. }),
        "{hurt:?}"
    );
    assert_eq!(r.held("compressed_ash"), 4, "料要全数退回");
    assert_eq!(hurt.press.ring.unwrap().life, 4, "失稳磨四点");

    // 每次泄压完开压不久又断电，第三次停下等人。
    for _ in 0..2 {
        r.power(2_000);
        r.run(35_000);
        assert!(matches!(r.read().press.phase, Phase::Pressing { .. }));
        r.power(0);
        r.run(4_000);
    }
    assert_eq!(r.read().press.phase, Phase::Halted);
    r.power(2_000);
    r.run(60_000);
    assert_eq!(r.read().press.phase, Phase::Halted, "不会自己重开");
    assert_eq!(r.held("compressed_ash"), 4);

    assert!(r.state.press_endgame(O, "gravity_reset"));
    assert!(!r.state.press_endgame(O, "gravity_reset"));
    r.run(35_000);
    assert_eq!(r.made("degenerate_matter"), 1, "{:?}", r.read());
}

#[test]
fn a_field_buffer_rides_through_a_short_outage() {
    let mut r = Rig::with_pairs(1);
    r.put(O.offset([0, -1, 0]), "field_buffer");
    r.flush();
    r.charge(Grade::One, 1);
    r.run(10_000);
    r.power(0);
    r.run(20_000);
    assert!(matches!(r.read().press.phase, Phase::Pressing { .. }));
    r.power(2_000);
    r.run(25_000);
    assert_eq!(r.made("degenerate_matter"), 1, "{:?}", r.read());
    assert_eq!(r.read().press.ring.unwrap().life, 7);
}
