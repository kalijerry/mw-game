use mw_console_series::{Bucket, Resolution, Series, SeriesError, KEEP};

const MINUTE_MS: u64 = 60_000;
const HOUR_MS: u64 = 3_600_000;
const DAY_MS: u64 = 86_400_000;

fn sign_frame(payload: &mut Vec<u8>) {
    let hash = payload.iter().fold(0xcbf29ce484222325u64, |acc, byte| {
        (acc ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
    });
    payload.extend_from_slice(&hash.to_le_bytes());
}

fn build_frame(last_ms: u64, levels: [&[Bucket]; 3]) -> Vec<u8> {
    let mut bytes = vec![1u8];
    bytes.extend_from_slice(&last_ms.to_le_bytes());
    for buckets in levels {
        bytes.extend_from_slice(&(buckets.len() as u16).to_le_bytes());
        for bucket in buckets {
            bytes.extend_from_slice(&bucket.start_ms.to_le_bytes());
            bytes.extend_from_slice(&bucket.count.to_le_bytes());
            for val in [bucket.sum, bucket.min, bucket.max, bucket.last] {
                bytes.extend_from_slice(&val.to_le_bytes());
            }
        }
    }
    sign_frame(&mut bytes);
    bytes
}

fn single_bucket(start_ms: u64, value: i64) -> Bucket {
    Bucket {
        start_ms,
        count: 1,
        sum: value,
        min: value,
        max: value,
        last: value,
    }
}

#[test]
fn empty_series_boundaries_and_first_record() {
    let empty = Series::new();
    for res in [Resolution::Minute, Resolution::Hour, Resolution::Day] {
        assert_eq!(empty.latest(res), None);
        assert!(empty.query(res, 0, u64::MAX).is_empty());
        assert!(empty.query(res, 42, 42).is_empty());
        assert!(empty.query(res, 100, 50).is_empty());
    }

    let encoded = empty.encode();
    let mut restored = Series::decode(&encoded).unwrap();
    assert_eq!(restored, empty);
    assert_eq!(restored.encode(), encoded);

    restored.record(0, 7).unwrap();
    for res in [Resolution::Minute, Resolution::Hour, Resolution::Day] {
        assert_eq!(restored.latest(res), Some(single_bucket(0, 7)));
    }
}

#[test]
fn hour_and_day_ring_retention_roundtrip() {
    let mut hourly = Series::new();
    let total_hours = (KEEP[1] as u64) + 5;
    for i in 0..total_hours {
        hourly.record(i * HOUR_MS, i as i64).unwrap();
    }
    let hours = hourly.query(Resolution::Hour, 0, u64::MAX);
    assert_eq!(hours.len(), KEEP[1]);
    assert_eq!(hours[0].start_ms, 5 * HOUR_MS);
    assert_eq!(hours[0].last, 5);
    assert_eq!(hourly.query(Resolution::Day, 0, u64::MAX).len(), 31);
    let hourly_bytes = hourly.encode();
    assert_eq!(Series::decode(&hourly_bytes).unwrap(), hourly);

    let mut daily = Series::new();
    let total_days = (KEEP[2] as u64) + 5;
    for i in 0..total_days {
        daily.record(i * DAY_MS, -(i as i64)).unwrap();
    }
    let days = daily.query(Resolution::Day, 0, u64::MAX);
    assert_eq!(days.len(), KEEP[2]);
    assert_eq!(days[0].start_ms, 5 * DAY_MS);
    assert_eq!(days[0].last, -5);
    let daily_bytes = daily.encode();
    assert_eq!(Series::decode(&daily_bytes).unwrap(), daily);
}

#[test]
fn half_open_window_and_max_timestamp_queries() {
    let mut s = Series::new();
    s.record(0, 10).unwrap();
    s.record(MINUTE_MS, 20).unwrap();
    s.record(2 * MINUTE_MS, -5).unwrap();

    assert_eq!(s.query(Resolution::Minute, 0, 0), []);
    assert_eq!(s.query(Resolution::Minute, 0, 1).len(), 1);
    assert_eq!(s.query(Resolution::Minute, 1, MINUTE_MS), []);
    assert_eq!(
        s.query(Resolution::Minute, MINUTE_MS, MINUTE_MS + 1)[0].last,
        20
    );
    assert_eq!(
        s.query(Resolution::Minute, MINUTE_MS, 2 * MINUTE_MS).len(),
        1
    );

    let tail_start = u64::MAX / MINUTE_MS * MINUTE_MS;
    s.record(u64::MAX, 99).unwrap();
    assert!(s
        .query(Resolution::Minute, tail_start, tail_start)
        .is_empty());
    let tail = s.query(Resolution::Minute, tail_start, u64::MAX);
    assert_eq!(tail, vec![single_bucket(tail_start, 99)]);
    assert_eq!(Series::decode(&s.encode()).unwrap(), s);
}

#[test]
fn monotonicity_rejects_regression_and_accepts_equal_timestamp() {
    let mut s = Series::new();
    s.record(120_000, 15).unwrap();
    s.record(120_000, -5).unwrap();
    s.record(120_000, 30).unwrap();

    let snapshot = s.encode();
    assert_eq!(s.record(119_999, 100), Err(SeriesError::TimeWentBack));
    assert_eq!(s.encode(), snapshot);

    for res in [Resolution::Minute, Resolution::Hour, Resolution::Day] {
        let b = s.latest(res).unwrap();
        assert_eq!(b.count, 3);
        assert_eq!(b.sum, 40);
        assert_eq!(b.min, -5);
        assert_eq!(b.max, 30);
        assert_eq!(b.last, 30);
    }
}

#[test]
fn corrupt_frames_with_valid_checksum_are_rejected() {
    assert_eq!(Series::decode(&[]), Err(SeriesError::Corrupt));
    assert_eq!(Series::decode(&[0]), Err(SeriesError::Version));

    let valid_zero = single_bucket(0, 5);
    let b_slice = [valid_zero];

    // Non-zero last_ms with all empty levels.
    let frame = build_frame(1, [&[], &[], &[]]);
    assert_eq!(Series::decode(&frame), Err(SeriesError::Corrupt));

    // Trailing garbage byte after valid empty payload.
    let mut trailing = build_frame(0, [&[], &[], &[]]);
    trailing.truncate(trailing.len() - 8);
    trailing.push(0xAA);
    sign_frame(&mut trailing);
    assert_eq!(Series::decode(&trailing), Err(SeriesError::Corrupt));

    // Level presence mismatch across Minute/Hour/Day.
    let mismatch_hour = build_frame(0, [&b_slice, &[], &b_slice]);
    assert_eq!(Series::decode(&mismatch_hour), Err(SeriesError::Corrupt));
    let mismatch_minute = build_frame(0, [&[], &b_slice, &b_slice]);
    assert_eq!(Series::decode(&mismatch_minute), Err(SeriesError::Corrupt));

    // Misaligned bucket start_ms.
    let bad_align = [single_bucket(1, 5)];
    let frame = build_frame(1, [&bad_align, &b_slice, &b_slice]);
    assert_eq!(Series::decode(&frame), Err(SeriesError::Corrupt));

    // Zero sample count.
    let zero_count = [Bucket {
        count: 0,
        ..valid_zero
    }];
    let frame = build_frame(0, [&zero_count, &b_slice, &b_slice]);
    assert_eq!(Series::decode(&frame), Err(SeriesError::Corrupt));

    // last outside [min, max].
    let bad_bounds = [Bucket {
        start_ms: 0,
        count: 2,
        sum: 10,
        min: 2,
        max: 8,
        last: 9,
    }];
    let frame = build_frame(0, [&bad_bounds, &b_slice, &b_slice]);
    assert_eq!(Series::decode(&frame), Err(SeriesError::Corrupt));

    // count == 1 with inconsistent min/max or sum/last.
    let bad_single_mm = [Bucket {
        start_ms: 0,
        count: 1,
        sum: 5,
        min: 4,
        max: 5,
        last: 5,
    }];
    let frame = build_frame(0, [&bad_single_mm, &b_slice, &b_slice]);
    assert_eq!(Series::decode(&frame), Err(SeriesError::Corrupt));

    let bad_single_sum = [Bucket {
        start_ms: 0,
        count: 1,
        sum: 6,
        min: 5,
        max: 5,
        last: 5,
    }];
    let frame = build_frame(0, [&bad_single_sum, &b_slice, &b_slice]);
    assert_eq!(Series::decode(&frame), Err(SeriesError::Corrupt));

    // Duplicate or decreasing bucket start_ms.
    let dup_ts = [single_bucket(0, 1), single_bucket(0, 5)];
    let frame = build_frame(0, [&dup_ts, &b_slice, &b_slice]);
    assert_eq!(Series::decode(&frame), Err(SeriesError::Corrupt));

    let rev_ts = [single_bucket(MINUTE_MS, 1), single_bucket(0, 5)];
    let frame = build_frame(0, [&rev_ts, &b_slice, &b_slice]);
    assert_eq!(Series::decode(&frame), Err(SeriesError::Corrupt));

    // Latest bucket does not match last_ms window.
    let stale_last = build_frame(MINUTE_MS, [&b_slice, &b_slice, &b_slice]);
    assert_eq!(Series::decode(&stale_last), Err(SeriesError::Corrupt));

    // Cross-resolution last value mismatch.
    let other_last = [single_bucket(0, 9)];
    let frame = build_frame(0, [&b_slice, &other_last, &b_slice]);
    assert_eq!(Series::decode(&frame), Err(SeriesError::Corrupt));

    // Bucket array exceeding KEEP limit.
    let too_many: Vec<Bucket> = (0..=KEEP[2])
        .map(|i| single_bucket(i as u64 * DAY_MS, 1))
        .collect();
    let last_day = (KEEP[2] as u64) * DAY_MS;
    let m_tail = [single_bucket(last_day, 1)];
    let h_tail = [single_bucket(last_day, 1)];
    let frame = build_frame(last_day, [&m_tail, &h_tail, &too_many]);
    assert_eq!(Series::decode(&frame), Err(SeriesError::Corrupt));
}

#[test]
fn deterministic_rollup_and_checkpoint_roundtrip_equivalence() {
    let mut continuous = Series::new();
    let mut checkpointed = Series::new();
    let mut state = 0x51A7_EED0_1234_5678u64;
    let mut at_ms = 0u64;

    for step in 0..400u64 {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        at_ms += (state >> 48) % 25_000;
        let value = ((state >> 32) % 1001) as i64 - 500;
        continuous.record(at_ms, value).unwrap();
        checkpointed.record(at_ms, value).unwrap();

        if step % 37 == 0 {
            let bytes = checkpointed.encode();
            checkpointed = Series::decode(&bytes).unwrap();
            assert_eq!(checkpointed.encode(), bytes);
        }
    }

    assert_eq!(continuous, checkpointed);
    assert_eq!(continuous.encode(), checkpointed.encode());

    for day in continuous.query(Resolution::Day, 0, u64::MAX) {
        let day_end = day.start_ms.saturating_add(DAY_MS);
        let hours = continuous.query(Resolution::Hour, day.start_ms, day_end);
        assert_eq!(day.count, hours.iter().map(|b| b.count).sum::<u32>());
        assert_eq!(day.sum, hours.iter().map(|b| b.sum).sum::<i64>());
        assert_eq!(day.min, hours.iter().map(|b| b.min).min().unwrap());
        assert_eq!(day.max, hours.iter().map(|b| b.max).max().unwrap());
        assert_eq!(day.last, hours.last().unwrap().last);
    }
}
