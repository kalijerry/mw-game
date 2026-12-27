//! 盐循环的批次、背压、调节和芯块寿命。
use mw_reactor::breeder::{Controls, Cycle};

#[test]
fn each_drive_trades_output_for_time() {
    for drive in 0..=3 {
        let mut line = Cycle::default();
        let c = Controls {
            drive,
            ..Default::default()
        };
        assert_eq!(line.salt_needed(), Some(4));
        assert!(line.load(3));
        assert_eq!(line.power(drive), 120 - 30 * u64::from(drive));
        let ticks = 600 / (1 + u64::from(drive));
        for _ in 1..ticks {
            line.tick(c);
        }
        assert_eq!(line.due(), [0; 4]);
        let mut line = Cycle::decode(&line.encode()).unwrap();
        line.tick(c);
        assert_eq!(line.due(), [1, 1, 3, 0]);
        assert_eq!(line.power(drive), 0);
        assert!(!line.deliver(2, 4));
        assert!(line.deliver(2, 2));
        assert!(line.deliver(0, 1));
        assert!(line.deliver(1, 1));
        assert!(!line.load(1));
        assert!(line.deliver(2, 1));
        assert!(!line.load(1));
        line.tick(Controls { process: true, ..c });
        assert_eq!(line.salt_needed(), Some(1));
        assert!(line.load(1));
        assert!(!line.load(1));
    }
}

#[test]
fn regulator_keeps_its_dead_band_after_reload() {
    let mut c = Cycle::default();
    for (stock, allowed) in [(3, true), (4, false), (2, false), (1, true)] {
        c.regulate(Controls {
            regulate: true,
            stock,
            ..Default::default()
        });
        c = Cycle::decode(&c.encode()).unwrap();
        assert_eq!(c.salt_needed().is_some(), allowed);
    }
}

#[test]
fn pellet_is_not_reloaded_before_return() {
    let mut c = Cycle::default();
    assert!(c.insert_pellet());
    for expected in [24, 12, 6, 3] {
        assert_eq!(c.power(0), expected);
        for _ in 0..300 {
            c.tick(Controls::default());
        }
    }
    assert_eq!(c.power(0), 0);
    assert!(!c.insert_pellet());
    assert_eq!(c.due(), [0, 0, 0, 1]);
    assert!(c.deliver(3, 1));
    assert!(c.insert_pellet());
    let bytes = c.encode();
    for n in 0..bytes.len() {
        assert!(Cycle::decode(&bytes[..n]).is_err());
    }
}
