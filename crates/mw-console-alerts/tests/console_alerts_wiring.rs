use mw_console_alerts::*;

const MIN: u64 = 60_000;
const HOUR: u64 = 3_600_000;

fn k(rule: u32, base: u32, subject: u64) -> Key {
    Key {
        rule,
        base,
        subject,
    }
}
fn r(id: u32, cmp: Cmp, threshold: i64, hold_ms: u64, clear_ms: u64, sev: Severity) -> Rule {
    Rule {
        id,
        kind: id as u16,
        cmp,
        threshold,
        hold_ms,
        clear_ms,
        severity: sev,
    }
}
fn qh(start_min: u16, end_min: u16, utc_offset_min: i32, bypass: Severity) -> QuietHours {
    QuietHours {
        start_min,
        end_min,
        utc_offset_min,
        bypass,
    }
}
fn al(key: Key, kind: AlertKind, at_ms: u64, severity: Severity) -> Alert {
    Alert {
        key,
        kind,
        at_ms,
        value: 42,
        severity,
    }
}
fn nt(key: Key, at_ms: u64, severity: Severity) -> Notification {
    Notification {
        key,
        at_ms,
        count: 1,
        summary: false,
        resolved: false,
        severity,
    }
}

fn frame(tag: u8, json: &str) -> Vec<u8> {
    let mut b = vec![1, tag];
    b.extend_from_slice(json.as_bytes());
    let sum = b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &x| {
        (h ^ u64::from(x)).wrapping_mul(0x100_0000_01b3)
    });
    b.extend_from_slice(&sum.to_le_bytes());
    b
}

struct Pipe(Evaluator, Notifier, Gate, Vec<Notification>);
impl Pipe {
    fn new(rules: Vec<Rule>, win: u64, q: QuietHours) -> Self {
        Self(
            Evaluator::new(rules),
            Notifier::new(win),
            Gate::new(q),
            vec![],
        )
    }
    fn step(&mut self, now_ms: u64) {
        let mut alerts = self.0.poll(now_ms);
        alerts.sort_by_key(|a| (a.at_ms, a.key));
        for a in alerts {
            if let Some(o) = self.1.push(a).and_then(|x| self.2.push(x)) {
                self.3.push(o);
            }
        }
        for s in self.1.flush(now_ms) {
            if let Some(o) = self.2.push(s) {
                self.3.push(o);
            }
        }
    }
    fn roundtrip(&mut self) {
        self.0 = Evaluator::decode(&self.0.encode()).unwrap();
        self.1 = Notifier::decode(&self.1.encode()).unwrap();
        self.2 = Gate::decode(&self.2.encode()).unwrap();
    }
}

#[test]
fn end_to_end_pipeline_routes_debounce_dedup_quiet_and_payload() {
    let rules = vec![
        r(1, Cmp::Ge, 80, 10_000, 5_000, Severity::Warn),
        r(2, Cmp::Le, 10, 0, 0, Severity::Critical),
    ];
    let mut p = Pipe::new(rules, 10 * MIN, qh(1380, 420, 480, Severity::Critical));
    let t0 = 15 * HOUR; // 23:00 UTC+8 (quiet hours start)
    p.0.feed(3, 101, 1, t0, 90).unwrap();
    p.0.feed(3, 102, 2, t0, 5).unwrap();
    p.step(t0);
    assert_eq!(p.3.len(), 1);
    assert_eq!((p.3[0].key.rule, p.3[0].severity), (2, Severity::Critical));

    p.0.feed(3, 101, 1, t0 + 20_000, 70).unwrap();
    p.0.feed(3, 101, 1, t0 + 30_000, 95).unwrap();
    p.step(t0 + 45_000);
    p.step(t0 + 11 * MIN);
    assert_eq!(p.3.len(), 1);
    assert_eq!(p.2.on_time(23 * HOUR - 1), None);

    let d = p.2.on_time(23 * HOUR).expect("quiet digest ready");
    assert_eq!((d.dropped, d.items.len()), (0, 3));
    assert!(!d.items[0].resolved && !d.items[0].summary);
    assert!(d.items[1].resolved);
    assert!(d.items[2].summary && d.items[2].count == 1);

    let payloads: Vec<PushPayload> = d
        .items
        .iter()
        .map(|n| build_payload("主矿区", n.key.base, "高温", n.count, n.resolved))
        .collect();
    assert_eq!(payloads[0].body, "高温");
    assert_eq!(payloads[1].body, "高温 已恢复");
    assert_eq!(payloads[2].url, "/base/3");
}

#[test]
fn evaluator_zero_delay_same_side_updates_and_boundary_settlement() {
    let mut e = Evaluator::new(vec![r(1, Cmp::Ge, 10, 0, 0, Severity::Info)]);
    e.feed(1, 2, 1, 100, 10).unwrap();
    e.feed(1, 2, 1, 100, 20).unwrap();
    e.feed(1, 2, 1, 100, 5).unwrap();
    let out = e.poll(100);
    let seq: Vec<_> = out.iter().map(|a| (a.kind, a.at_ms, a.value)).collect();
    assert_eq!(
        seq,
        [(AlertKind::Fired, 100, 10), (AlertKind::Resolved, 100, 5)]
    );
    assert_eq!(out[0].key, k(1, 1, 2));

    let mut e = Evaluator::new(vec![r(2, Cmp::Ge, 10, 500, 0, Severity::Warn)]);
    e.feed(1, 2, 2, 0, 15).unwrap();
    e.feed(1, 2, 2, 300, 25).unwrap();
    e.feed(1, 2, 2, 500, 0).unwrap();
    let seq: Vec<_> = e
        .poll(500)
        .iter()
        .map(|a| (a.kind, a.at_ms, a.value))
        .collect();
    assert_eq!(
        seq,
        [(AlertKind::Fired, 500, 25), (AlertKind::Resolved, 500, 0)]
    );

    assert_eq!(e.feed(1, 2, 2, 499, 0), Err(FeedError::TimeWentBack));
    assert_eq!(e.feed(1, 3, 2, 100, 15), Ok(()));
    assert_eq!(e.poll(600).len(), 1);
}

#[test]
fn notifier_zero_window_and_unflushed_rollover_order() {
    let (k1, k2) = (k(1, 2, 10), k(1, 1, 20));
    let mut zero = Notifier::new(0);
    assert!(zero
        .push(al(k1, AlertKind::Fired, 0, Severity::Info))
        .is_some());
    assert!(zero
        .push(al(k1, AlertKind::Fired, 1, Severity::Info))
        .is_some());
    assert!(zero.flush(1000).is_empty());

    let mut n = Notifier::new(500);
    let res = n
        .push(al(k1, AlertKind::Resolved, 0, Severity::Warn))
        .unwrap();
    assert!(res.resolved && res.count == 1);
    for (key, t, want) in [
        (k1, 10, true),
        (k1, 20, false),
        (k2, 10, true),
        (k2, 30, false),
        (k2, 40, false),
        (k1, 510, true),
        (k2, 510, true),
    ] {
        assert_eq!(
            n.push(al(key, AlertKind::Fired, t, Severity::Warn))
                .is_some(),
            want
        );
    }
    let flushed = n.flush(600);
    let got: Vec<_> = flushed.iter().map(|i| (i.key, i.count, i.at_ms)).collect();
    assert_eq!(got, [(k2, 2, 510), (k1, 1, 510)]);
    assert!(flushed.iter().all(|i| i.summary));
}

#[test]
fn quiet_hours_disabled_boundaries_and_digest_displacement() {
    for q in [
        qh(600, 600, 0, Severity::Critical),
        qh(1440, 60, 0, Severity::Critical),
        qh(60, 1440, 0, Severity::Critical),
    ] {
        assert!(!q.is_quiet(0) && !q.is_quiet(600 * MIN));
        let mut g = Gate::new(q);
        let n = nt(k(1, 1, 1), 600 * MIN, Severity::Info);
        assert_eq!(g.push(n), Some(n));
    }

    let mut g = Gate::new(qh(0, 60, 0, Severity::Critical));
    for i in 1..=20u64 {
        assert_eq!(g.push(nt(k(1, 1, i), i * 1000, Severity::Info)), None);
    }
    assert_eq!(g.push(nt(k(1, 1, 99), 500, Severity::Info)), None);
    let d = g.on_time(HOUR).unwrap();
    assert_eq!((d.items.len(), d.dropped), (20, 1));
    assert_eq!((d.items[0].at_ms, d.items[19].at_ms), (500, 19_000));
}

#[test]
fn save_restore_determinism_across_full_pipeline() {
    let rules = vec![
        r(1, Cmp::Ge, 10, 5_000, 3_000, Severity::Warn),
        r(2, Cmp::Le, 5, 2_000, 2_000, Severity::Info),
    ];
    let q = qh(0, 120, 0, Severity::Critical);
    let mut p1 = Pipe::new(rules.clone(), 30_000, q);
    let mut p2 = Pipe::new(rules, 30_000, q);
    for (t, rule_id, v) in [
        (0, 1, 12),
        (1_000, 2, 3),
        (10_000, 1, 8),
        (15_000, 1, 15),
        (25_000, 2, 9),
        (30_000, 1, 20),
    ] {
        p1.0.feed(4, 7, rule_id, t, v).unwrap();
        p1.step(t);
        p2.0.feed(4, 7, rule_id, t, v).unwrap();
        p2.step(t);
        p2.roundtrip();
    }
    p1.step(2 * HOUR);
    p2.step(2 * HOUR);
    assert_eq!(p1.3, p2.3);
    assert_eq!(p1.2.on_time(2 * HOUR), p2.2.on_time(2 * HOUR));
    assert_eq!(
        (p1.0.encode(), p1.1.encode(), p1.2.encode()),
        (p2.0.encode(), p2.1.encode(), p2.2.encode())
    );
}

#[test]
fn decode_rejects_wrong_headers_corrupt_checksums_and_invalid_states() {
    let e_bytes = Evaluator::new(vec![]).encode();
    let n_bytes = Notifier::new(1000).encode();
    let g_bytes = Gate::new(qh(0, 60, 0, Severity::Critical)).encode();

    assert_eq!(Notifier::decode(&e_bytes), Err(DecodeError::Header));
    assert_eq!(Gate::decode(&n_bytes), Err(DecodeError::Header));
    assert_eq!(Digest::decode(&g_bytes), Err(DecodeError::Header));
    assert_eq!(QuietHours::decode(&[]), Err(DecodeError::Header));
    assert_eq!(
        Evaluator::decode(&[2, 1, 0, 0, 0, 0, 0, 0, 0, 0]),
        Err(DecodeError::Header)
    );

    let mut flipped = e_bytes.clone();
    *flipped.last_mut().unwrap() ^= 0xff;
    assert_eq!(Evaluator::decode(&flipped), Err(DecodeError::Corrupt));

    let spaced = frame(
        4,
        r#"{ "start_min": 0, "end_min": 60, "utc_offset_min": 0, "bypass": "Warn" }"#,
    );
    assert_eq!(QuietHours::decode(&spaced), Err(DecodeError::Invalid));

    let bad_n = frame(
        2,
        r#"{"window_ms":0,"windows":[[{"rule":1,"base":1,"subject":1},{"start_ms":0,"repeats":0,"severity":"Warn"}]],"pending":[]}"#,
    );
    assert_eq!(Notifier::decode(&bad_n), Err(DecodeError::Invalid));

    let bad_e = frame(
        1,
        r#"{"rules":{},"tracks":[[{"rule":9,"base":1,"subject":1},{"through":10,"value":1,"fired":false,"since":10}]],"pending":[]}"#,
    );
    assert_eq!(Evaluator::decode(&bad_e), Err(DecodeError::Invalid));
}
