//! 编码、样例文件和归并。样例 `samples/v1.mwop` 供读取方开发对照。

use mw_optrace::*;

/// 2026-12-23T23:00:00.000Z。
const START: u64 = 1_798_066_800_000;

fn sample() -> Vec<Event> {
    let event = |t_us, kind, trace, action| Event {
        t_us,
        ..Event::new(kind, trace, action)
    };
    let seen = |e: Event| Event {
        own: Some([10.5, 64., -3.5]),
        target: Some([14.5, 64., -3.5]),
        ..e
    };
    let sent = |e: Event, op| Event { op, ..e };
    let done = |e: Event, op, outcome| Event { op, outcome, ..e };
    use Action::{Attack, Place};
    use Kind::*;
    let mut all = vec![
        // 一次被拒的攻击：排队 40 毫秒，往返 250 毫秒。
        seen(event(1_000, Press, 1, Attack)),
        seen(event(1_200, Queued, 1, Attack)),
        sent(event(41_200, Sent, 1, Attack), 7),
        Event {
            server_us: 9_000_166_200,
            reject: Some(Reject {
                rule: 1,
                actual: 4_700.,
                limit: 4_000.,
                object: 99,
            }),
            ..done(event(291_200, Reply, 1, Attack), 7, Outcome::NotExecuted)
        },
        done(
            event(297_000, Delivered, 1, Attack),
            7,
            Outcome::NotExecuted,
        ),
        // 一次成功的放置。
        seen(event(300_000, Press, 2, Place)),
        seen(event(300_100, Queued, 2, Place)),
        sent(event(300_900, Sent, 2, Place), 8),
        done(event(552_900, Reply, 2, Place), 8, Outcome::Applied),
        done(event(560_000, Delivered, 2, Place), 8, Outcome::Applied),
        event(590_000, Effect, 2, Place),
    ];
    for (ev, e) in (1..).zip(&mut all) {
        e.ev = ev;
    }
    all
}

const FILE: &[u8] = include_bytes!("../samples/v1.mwop");

#[test]
fn the_sample_file_matches_the_current_encoding() {
    if std::env::var_os("MW_WRITE_SAMPLE").is_some() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/samples/v1.mwop");
        std::fs::write(path, encode(START, &sample())).unwrap();
    }
    assert_eq!(encode(START, &sample()), FILE);
    let read = decode(FILE).unwrap();
    assert_eq!((read.start_unix_ms, read.events), (START, sample()));
}

#[test]
fn a_damaged_file_says_why() {
    assert_eq!(decode(b"nope"), Err(DecodeError::Magic));
    assert_eq!(decode(&FILE[..FILE.len() - 1]), Err(DecodeError::Truncated));
    let mut newer = FILE.to_vec();
    newer[4] = 9;
    assert_eq!(decode(&newer), Err(DecodeError::Version(9)));
}

#[test]
fn summaries_give_the_round_trip_and_the_clock_offset() {
    let events = sample();
    let ops = summarize(&events);
    assert_eq!(ops.len(), 2);
    assert_eq!((ops[0].op, ops[0].outcome), (7, Outcome::NotExecuted));
    assert_eq!(ops[0].reject.map(|r| r.rule), Some(1));
    assert_eq!(ops[1].effect, Some(590_000));
    assert_eq!(round_trip(&ops), Some(252_000));
    let sample = ClockSample::of(&events[2], &events[3]).unwrap();
    assert_eq!(clock_offset(&[sample]), Some(9_000_000_000));
    assert_eq!(clock_offset(&[]), None);
}

#[test]
fn a_log_that_is_off_never_allocates() {
    let log = OpLog::new(8);
    log.set_enabled(false);
    log.pressed(Button::Primary);
    for i in 0..100 {
        log.record(Event::new(Kind::Sent, i, Action::Other));
    }
    assert_eq!((log.reserved(), log.events().len()), (0, 0));
    assert_eq!(log.take_press(Button::Primary), None);
}

#[cfg(feature = "record")]
#[test]
fn the_ring_keeps_the_newest_and_a_press_is_used_once() {
    let log = OpLog::new(8);
    for i in 0..20 {
        log.record(Event::new(Kind::Sent, i, Action::Other));
    }
    let kept: Vec<u64> = log.events().iter().map(|e| e.trace).collect();
    assert_eq!(kept, (12..20).collect::<Vec<_>>());
    log.pressed(Button::Secondary);
    assert_eq!(log.take_press(Button::Primary), None);
    assert!(log.take_press(Button::Secondary).is_some());
    assert_eq!(log.take_press(Button::Secondary), None);
}
