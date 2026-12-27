use mw_yield::{batches_for, grade, Factor, Reading, Scale, CLEANLINESS};

static OVERLAY: Scale = Scale {
    factor: Factor::Overlay,
    steps: &[(3, 1000), (1, 500)],
};

fn clean(value: u32) -> Reading {
    Reading {
        scale: &CLEANLINESS,
        value,
    }
}

#[test]
fn cleanliness_table_for_eight_chips() {
    let good = |v| grade(8, &[clean(v)]).map(|b| (b.good, b.scrap));
    assert_eq!(good(100), Some((8, 0)));
    assert_eq!(good(99), Some((8, 0)));
    assert_eq!(good(98), Some((7, 1)));
    assert_eq!(good(95), Some((7, 1)));
    assert_eq!(good(94), Some((6, 2)));
    assert_eq!(good(90), Some((6, 2)));
    assert_eq!(good(89), None);
}

#[test]
fn the_worst_condition_decides_and_is_named() {
    let overlay = |value| Reading {
        scale: &OVERLAY,
        value,
    };
    let batch = grade(8, &[clean(95), overlay(1)]).unwrap();
    assert_eq!((batch.good, batch.limit), (4, Some(Factor::Overlay)));
    let batch = grade(8, &[clean(95), overlay(3)]).unwrap();
    assert_eq!((batch.good, batch.limit), (7, Some(Factor::Cleanliness)));
    let full = grade(8, &[clean(99), overlay(3)]).unwrap();
    assert_eq!((full.good, full.scrap, full.limit), (8, 0, None));
    assert_eq!(grade(8, &[clean(99), overlay(0)]), None);
}

#[test]
fn a_batch_with_nothing_good_does_not_start() {
    assert_eq!(grade(1, &[clean(95)]), None);
    assert_eq!(grade(1, &[clean(99)]).map(|b| b.good), Some(1));
}

#[test]
fn orders_count_real_output() {
    assert_eq!(batches_for(100, 8), Some(13));
    assert_eq!(batches_for(100, 6), Some(17));
    assert_eq!(batches_for(1, 0), None);
}
