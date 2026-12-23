//! 靶块：中箭后接通一小段时间，累计次数。

use mw_circuit::*;

const AT: Cell = [0, 0, 0];
const LAMP: Cell = [1, 0, 0];

#[test]
fn strike_powers_for_a_moment_and_counts() {
    let mut site = Site::new();
    site.edit(AT, Some(Piece::Sensor(Sensor::Target)));
    site.edit(LAMP, Some(Piece::Lamp(Look::Off)));
    site.advance(0, &[]);
    site.advance(200, &[]);
    assert_eq!(site.level(LAMP), 0);
    assert_eq!(site.strike(LAMP), None, "只有靶块能射中发信号");

    assert_eq!(site.strike(AT), Some(1));
    site.advance(400, &[]);
    assert!(site.level(LAMP) > 0);

    let saved = site.save().unwrap();
    site.advance(2_000, &[]);
    assert_eq!(site.level(LAMP), 0, "到时自己断开");
    assert_eq!(site.strike(AT), Some(2));

    // 读档后还记得剩下的接通时间。
    let mut loaded = Site::load(&saved).unwrap();
    loaded.load_chunk(
        [0, 0, 0],
        16,
        &[
            (AT, Piece::Sensor(Sensor::Target)),
            (LAMP, Piece::Lamp(Look::Off)),
        ],
    );
    loaded.advance(600, &[]);
    assert!(loaded.level(LAMP) > 0);
    loaded.advance(2_000, &[]);
    assert_eq!(loaded.level(LAMP), 0);
}
