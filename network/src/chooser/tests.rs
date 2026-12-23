use super::*;

const KB: u64 = 1024;

fn slow_quic(c: &Chooser) {
    for _ in 0..SAMPLES {
        c.quic_done(30 * KB, Duration::from_secs(4));
    }
}

#[test]
fn a_healthy_quic_line_is_never_second_guessed() {
    let (c, now) = (Chooser::default(), Instant::now());
    for _ in 0..50 {
        c.quic_done(30 * KB, Duration::from_millis(600));
        assert!(!c.bulk_over_tcp(now));
    }
}

#[test]
fn a_throttled_quic_line_moves_bulk_to_tcp_and_comes_back() {
    let (c, now) = (Chooser::default(), Instant::now());
    slow_quic(&c);
    assert!(c.bulk_over_tcp(now), "慢了就分一个去试");
    assert!(!c.bulk_over_tcp(now), "同时只试一个");
    c.tcp_done(now, Some((30 * KB, Duration::from_secs(2))), false);
    assert!(c.bulk_over_tcp(now), "第一个含建连，接着试第二个");
    c.tcp_done(now, Some((30 * KB, Duration::from_millis(700))), true);
    assert!(c.bulk_over_tcp(now) && c.bulk_over_tcp(now), "全部改走 TCP");
    let later = now + STAY;
    assert!(!c.bulk_over_tcp(later), "到期回 QUIC 重新量");
}

#[test]
fn tcp_must_be_clearly_faster_and_working() {
    let now = Instant::now();
    for sample in [None, Some((30 * KB, Duration::from_secs(3)))] {
        let c = Chooser::default();
        slow_quic(&c);
        assert!(c.bulk_over_tcp(now));
        c.tcp_done(now, sample, true);
        assert!(!c.bulk_over_tcp(now), "{sample:?}");
        assert!(c.bulk_over_tcp(now + TRIAL_EVERY), "过一阵再试");
    }
    // 试探中途被取消，不会卡住以后的试探。
    let c = Chooser::default();
    slow_quic(&c);
    drop(c.divert().expect("该试了"));
    assert!(c.divert().is_none());
    assert!(c.bulk_over_tcp(Instant::now() + TRIAL_EVERY));
    // 已经换过去之后 TCP 断了，马上回 QUIC。
    let c = Chooser::default();
    slow_quic(&c);
    assert!(c.bulk_over_tcp(now));
    c.tcp_done(now, Some((30 * KB, Duration::from_millis(500))), true);
    c.tcp_done(now, None, true);
    assert!(!c.bulk_over_tcp(now));
}

#[test]
fn quic_is_sought_again_with_growing_gaps() {
    let (c, start) = (Chooser::default(), Instant::now());
    let tries: Vec<u64> = (0..200)
        .filter(|&s| c.seek_quic(start + Duration::from_secs(s)))
        .collect();
    assert_eq!(tries, [2, 6, 14, 30, 62, 122, 182]);
}

#[test]
fn dead_quic_prefers_tcp_until_next_seek_then_resets_when_ready() {
    let (c, now) = (Chooser::default(), Instant::now());
    assert!(!c.prefer_tcp(now));
    c.quic_dead(now);
    assert!(c.prefer_tcp(now + Duration::from_secs(1)));
    assert!(!c.prefer_tcp(now + SEEK_FIRST));
    assert!(c.seek_quic(now + SEEK_FIRST));
    c.quic_ready();
    assert!(!c.prefer_tcp(now));
}
