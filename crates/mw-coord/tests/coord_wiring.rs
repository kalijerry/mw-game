//! 跨模块接线集成测试：串联 `lib` 算术/换算/散列与 `bytes` 变长/定长编码。

use mw_coord::{
    coord, coord3, delta, delta3, dist_sq, fixed_at, floor, floor_mm, from_i64, gap_sq, hash_bits,
    put, put3, put_fixed, shift, take, take3, BadCoord, Coord, HORIZONTAL_LIMIT, LEN, WORLD_LIMIT,
};

fn boundary_points() -> Vec<[Coord; 3]> {
    let limit = HORIZONTAL_LIMIT;
    let over_i32 = Coord::from(i32::MAX) + 1;
    let under_i32 = Coord::from(i32::MIN) - 1;
    vec![
        [0, 0, 0],
        [1, -1, 63],
        [-64, 64, -65],
        [over_i32, 0, under_i32],
        [limit, -limit, limit / 2],
        [-limit, limit, -(limit / 2)],
        [Coord::MIN, 0, Coord::MAX],
        [Coord::MAX, Coord::MIN, -1],
    ]
}

#[test]
fn constants_and_from_i64_preserve_full_64bit_range() {
    assert_eq!(HORIZONTAL_LIMIT, WORLD_LIMIT);
    assert_eq!(LEN, std::mem::size_of::<Coord>());
    assert_eq!(LEN, 8);

    for v in [
        Coord::MIN,
        -HORIZONTAL_LIMIT,
        Coord::from(i32::MIN) - 1,
        -1,
        0,
        1,
        Coord::from(i32::MAX) + 1,
        HORIZONTAL_LIMIT,
        Coord::MAX,
    ] {
        assert_eq!(from_i64(v), Some(v));
    }
}

#[test]
fn coord3_shift_delta3_round_trip_across_boundaries() {
    let origin = coord3([0, 0, 0]);
    let offset = [i32::MAX, 0, i32::MIN];
    let moved = shift(origin, offset);
    assert_eq!(moved, [Coord::from(i32::MAX), 0, Coord::from(i32::MIN)]);
    assert_eq!(delta3(moved, origin), offset);
    assert_eq!(delta3(origin, moved), [i32::MIN + 1, 0, i32::MAX]);

    // 远离原点的 64 位坐标平移后，相对位移仍精确可逆。
    let far = [HORIZONTAL_LIMIT - 10, -HORIZONTAL_LIMIT + 10, 1_i64 << 40];
    let step = [10, -10, -123_456];
    let next = shift(far, step);
    assert_eq!(
        next,
        [HORIZONTAL_LIMIT, -HORIZONTAL_LIMIT, (1_i64 << 40) - 123_456]
    );
    assert_eq!(delta3(next, far), step);

    // 跨过 i32 边界 1 格即饱和到两端，不回绕。
    let max_i32 = Coord::from(i32::MAX);
    let min_i32 = Coord::from(i32::MIN);
    assert_eq!(delta(max_i32, 0), i32::MAX);
    assert_eq!(delta(max_i32 + 1, 0), i32::MAX);
    assert_eq!(delta(min_i32, 0), i32::MIN);
    assert_eq!(delta(min_i32 - 1, 0), i32::MIN);
    assert_eq!(delta(0, Coord::MIN), i32::MAX);
    assert_eq!(delta(0, Coord::MAX), i32::MIN);
    assert_eq!(delta(Coord::MAX, Coord::MAX), 0);
    assert_eq!(delta(Coord::MIN, Coord::MIN), 0);
    assert_eq!(
        delta3([Coord::MAX, Coord::MIN, 5], [Coord::MIN, Coord::MAX, 5]),
        [i32::MAX, i32::MIN, 0]
    );
}

#[test]
fn gap_sq_and_dist_sq_are_symmetric_and_capped_without_overflow() {
    let cap = i64::MAX / 4;
    assert_eq!(gap_sq(42, 42), 0);
    assert_eq!(gap_sq(-5, 7), 144);
    assert_eq!(gap_sq(7, -5), gap_sq(-5, 7));

    // 恰好不封顶与超过封顶的边界。
    let span: Coord = 1_000_000;
    assert_eq!(gap_sq(0, span), 1_000_000_000_000);
    assert_eq!(gap_sq(-span, span), 4_000_000_000_000);
    assert_eq!(gap_sq(Coord::MIN, Coord::MAX), cap);
    assert_eq!(gap_sq(Coord::MAX, Coord::MIN), cap);
    assert_eq!(gap_sq(0, HORIZONTAL_LIMIT), cap);

    // 三轴同时封顶相加仍不溢出。
    let a = [Coord::MIN, Coord::MAX, -HORIZONTAL_LIMIT];
    let b = [Coord::MAX, Coord::MIN, HORIZONTAL_LIMIT];
    assert_eq!(dist_sq(a, b), cap * 3);
    assert_eq!(dist_sq(b, a), dist_sq(a, b));
    assert_eq!(dist_sq(a, a), 0);

    // 平移前后平方距离保持一致。
    let base = [1_i64 << 36, -(1_i64 << 35), HORIZONTAL_LIMIT / 3];
    let target = shift(base, [3, 4, 12]);
    assert_eq!(dist_sq(base, target), 169);
    assert_eq!(dist_sq(target, base), 169);
}

#[test]
fn hash_bits_matches_i32_and_mixes_high_bits() {
    // i32 范围内与低 32 位一致。
    for v in [i32::MIN, -1024, -1, 0, 1, 1024, i32::MAX] {
        let c = coord(v);
        assert_eq!(hash_bits(c), v as u32);
    }

    // 相隔 2^32 的世界坐标散列不同，避免远距离周期重复。
    let stride = 1_i64 << 32;
    for base in [0_i64, 1, -1, 12345, -98765, HORIZONTAL_LIMIT - stride] {
        let h0 = hash_bits(base);
        let h1 = hash_bits(base + stride);
        assert_ne!(h0, h1, "hash collided across 2^32 stride at {base}");
        assert_eq!(h0, hash_bits(base));
    }

    assert_ne!(hash_bits(-HORIZONTAL_LIMIT), hash_bits(HORIZONTAL_LIMIT));
    assert_ne!(hash_bits(Coord::MIN), hash_bits(Coord::MAX));
}

#[test]
fn floor_and_floor_mm_wire_with_bytes_across_negative_and_limit_bounds() {
    let cases: &[(f64, Coord, Coord)] = &[
        (-0.0, 0, 0),
        (-0.0001, -1, -1),
        (-1.25, -2, -1250),
        (0.9999, 0, 999),
        (123.456, 123, 123_456),
        (
            HORIZONTAL_LIMIT as f64,
            HORIZONTAL_LIMIT,
            HORIZONTAL_LIMIT * 1000,
        ),
        (
            -(HORIZONTAL_LIMIT as f64),
            -HORIZONTAL_LIMIT,
            -HORIZONTAL_LIMIT * 1000,
        ),
    ];

    let mut varint = Vec::new();
    let mut fixed = Vec::new();
    for &(input, expect_cell, expect_mm) in cases {
        let cell = floor(input).expect("valid cell coordinate");
        let mm = floor_mm(input).expect("valid mm coordinate");
        assert_eq!(cell, expect_cell);
        assert_eq!(mm, expect_mm);

        put(&mut varint, cell);
        put(&mut varint, mm);
        put_fixed(&mut fixed, [cell, 0, mm]);
    }

    let mut cursor = varint.as_slice();
    for (idx, &(_, expect_cell, expect_mm)) in cases.iter().enumerate() {
        assert_eq!(take(&mut cursor), Ok(expect_cell));
        assert_eq!(take(&mut cursor), Ok(expect_mm));
        assert_eq!(
            fixed_at(&fixed, idx * 3 * LEN),
            Some([expect_cell, 0, expect_mm])
        );
    }
    assert!(cursor.is_empty());

    for bad in [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        -1e30,
        1e30,
        HORIZONTAL_LIMIT as f64 + 1.0,
        -(HORIZONTAL_LIMIT as f64) - 1.0,
    ] {
        assert_eq!(floor(bad), None);
        assert_eq!(floor_mm(bad), None);
    }
}

#[test]
fn varint_and_fixed_wiring_preserves_geometry_and_hash() {
    let points = boundary_points();
    let mut varint_a = Vec::new();
    let mut varint_b = Vec::new();
    let mut fixed_a = Vec::new();
    let mut fixed_b = Vec::new();

    for &p in &points {
        put3(&mut varint_a, p);
        put3(&mut varint_b, p);
        put_fixed(&mut fixed_a, p);
        put_fixed(&mut fixed_b, p);
    }

    // 编码结果完全确定。
    assert_eq!(varint_a, varint_b);
    assert_eq!(fixed_a, fixed_b);
    assert_eq!(fixed_a.len(), points.len() * 3 * LEN);

    let mut cursor = varint_a.as_slice();
    let anchor = points[0];
    for (idx, &original) in points.iter().enumerate() {
        let from_varint = take3(&mut cursor).expect("decode varint triple");
        let from_fixed = fixed_at(&fixed_a, idx * 3 * LEN).expect("read fixed triple");
        assert_eq!(from_varint, original);
        assert_eq!(from_fixed, original);
        assert_eq!(delta3(from_varint, anchor), delta3(from_fixed, anchor));
        assert_eq!(dist_sq(from_varint, anchor), dist_sq(from_fixed, anchor));
        for axis in 0..3 {
            assert_eq!(
                gap_sq(from_varint[axis], anchor[axis]),
                gap_sq(original[axis], anchor[axis])
            );
            assert_eq!(hash_bits(from_varint[axis]), hash_bits(from_fixed[axis]));
        }
    }
    assert!(cursor.is_empty());
}

#[test]
fn varint_canonical_encoding_and_bad_coord_contract() {
    let expected_lens: &[(Coord, usize)] = &[
        (0, 1),
        (63, 1),
        (-64, 1),
        (64, 2),
        (-65, 2),
        (Coord::MIN, 10),
        (Coord::MAX, 10),
    ];

    for &(v, len) in expected_lens {
        let mut buf = Vec::new();
        put(&mut buf, v);
        assert_eq!(buf.len(), len, "unexpected varint length for {v}");
        let mut cursor = buf.as_slice();
        assert_eq!(take(&mut cursor), Ok(v));
        assert!(cursor.is_empty());
    }

    // 第十字节有效位超过 1 时必须拒绝，且不推进切片。
    let mut bad_tenth = [0xff_u8; 10];
    bad_tenth[9] = 0x02;
    let mut rest: &[u8] = &bad_tenth;
    let err = take(&mut rest).expect_err("tenth byte payload > 1 must fail");
    assert_eq!(err, BadCoord);
    assert_eq!(rest, &bad_tenth);

    // take3 在第二、第三个坐标损坏时同样保持 input 原位不动。
    let partial_second: &[u8] = &[0x01, 0x80];
    let mut rest2 = partial_second;
    assert_eq!(take3(&mut rest2), Err(BadCoord));
    assert_eq!(rest2, partial_second);

    let partial_third: &[u8] = &[0x01, 0x02, 0x80, 0x00];
    let mut rest3 = partial_third;
    assert_eq!(take3(&mut rest3), Err(BadCoord));
    assert_eq!(rest3, partial_third);

    // BadCoord 实现 Display 与 Error。
    let msg = format!("{err}");
    assert!(!msg.is_empty());
    let as_err: &dyn std::error::Error = &err;
    assert_eq!(as_err.to_string(), msg);
}

#[test]
fn fixed_at_boundary_and_overflow_checks() {
    let empty: &[u8] = &[];
    assert_eq!(fixed_at(empty, 0), None);

    let mut table = Vec::new();
    let row0 = [-HORIZONTAL_LIMIT, -1, 0];
    let row1 = [Coord::MIN, HORIZONTAL_LIMIT, Coord::MAX];
    put_fixed(&mut table, row0);
    put_fixed(&mut table, row1);

    assert_eq!(fixed_at(&table, 0), Some(row0));
    assert_eq!(fixed_at(&table, 3 * LEN), Some(row1));
    assert_eq!(fixed_at(&table, 3 * LEN + 1), None);
    assert_eq!(fixed_at(&table, table.len()), None);
    assert_eq!(fixed_at(&table, usize::MAX - LEN), None);
    assert_eq!(fixed_at(&table, usize::MAX), None);
}
