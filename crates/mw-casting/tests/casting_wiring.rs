//! 砂床浇铸跨模块接线与不变量测试：流动守恒、成色边界、文本/窗口协议、存档校验与 64 位坐标。

use mw_casting::{
    bed_text, parse_bed, pour, reach, read_window, tin_permille, window, Alloy, Bed, Beds, Cell,
    Cut, Layout, Mold, Stop, COPPER, DOMAIN, H, LAYOUTS, MAX_TIN, SPOUT, TIN, W, WINDOW,
};
use mw_coord::Coord;
use mw_save::Writer;
use std::collections::BTreeSet;

fn carve(layout: usize, tin: u32, segs: &[(Cell, Cell)]) -> Bed {
    let mut b = Bed::default();
    assert!(b.select(layout));
    b.tin = tin;
    for &(a, c) in segs {
        for y in a.1.min(c.1)..=a.1.max(c.1) {
            for x in a.0.min(c.0)..=a.0.max(c.0) {
                b.dig((x, y), true);
            }
        }
    }
    b
}

fn tools() -> Bed {
    let s = ((1, 8), (16, 8));
    let a = ((9, 5), (9, 7));
    let p = ((16, 5), (16, 7));
    let h = ((12, 9), (12, 10));
    carve(0, 1, &[s, a, p, h])
}

fn bell() -> Bed {
    let s = ((1, 8), (14, 8));
    let l = ((7, 9), (7, 11));
    let m = ((12, 9), (12, 11));
    let r = ((12, 11), (21, 11));
    carve(1, 3, &[s, l, m, r])
}

fn winning_beds() -> [Bed; 4] {
    let mut ing = vec![((1, 8), (20, 8))];
    ing.extend([5, 10, 15, 20].map(|x| ((x, 6), (x, 10))));
    let b = ((1, 8), (18, 8));
    let s = ((8, 7), (8, 7));
    let h = ((18, 7), (18, 7));
    [tools(), bell(), carve(2, 1, &ing), carve(3, 1, &[b, s, h])]
}

fn raw_bed_save(layout: u8, tin: u8, rows: &[u32; H as usize]) -> Vec<u8> {
    let mut w = Writer::new();
    w.u8(1).u32(1).coords([0, 0, 0]).u8(layout).u8(tin);
    rows.iter().for_each(|r| {
        w.u32(*r);
    });
    w.u32(0).finish()
}

#[test]
fn layout_and_mold_metadata_invariants() {
    assert!(!COPPER.is_empty() && !TIN.is_empty());
    assert_eq!((DOMAIN, WINDOW), ("sand-casting", b'B'));
    assert_eq!(tin_permille(0, 0), 0);

    let mut keys = BTreeSet::new();
    for l in LAYOUTS {
        assert!(keys.insert(l.key) && l.copper > 0 && l.pot > 0);
        assert!(l.good.0 <= l.good.1 && !l.molds.is_empty());
        assert!(l.molds.iter().map(Mold::size).sum::<u32>() < l.pot);

        let mut prev = 0;
        for tin in 0..=MAX_TIN {
            let r = reach(tin_permille(l.copper, tin));
            assert!(r >= prev);
            prev = r;
        }
        for m in l.molds {
            assert!(!(m.at.0 > 0 && m.has((m.at.0 - 1, m.at.1))));
            assert!(!(m.at.1 > 0 && m.has((m.at.0, m.at.1 - 1))));
            assert!(!m.has((W, H)));
        }
    }
}

#[test]
fn pour_bfs_flow_conservation_and_determinism() {
    for bed in winning_beds() {
        let layout = bed.layout();
        let first = bed.pour();
        assert_eq!(first, pour(layout, bed.cut(), bed.tin));
        assert!(first.done() && first.flow.stop == Stop::Spread);

        let order = &first.flow.order;
        assert_eq!(order[0], (SPOUT, 0));
        assert!(order.len() as u32 <= layout.pot);

        let max_reach = reach(tin_permille(layout.copper, bed.tin));
        let mut seen = BTreeSet::new();
        let (mut prev_steps, mut mold_hits) = (0, 0u32);
        for &(cell, steps) in order {
            assert!(cell.0 < W && cell.1 < H && seen.insert(cell));
            assert!(steps >= prev_steps && steps <= max_reach);
            prev_steps = steps;
            if cell != SPOUT {
                assert!(bed.cut().get(cell) || layout.mold_at(cell).is_some());
                let adj = order.iter().any(|&(p, ps)| {
                    ps + 1 == steps && p.0.abs_diff(cell.0) + p.1.abs_diff(cell.1) == 1
                });
                assert!(adj, "cell {cell:?} missing predecessor at {}", steps - 1);
            }
            mold_hits += u32::from(layout.mold_at(cell).is_some());
        }
        assert_eq!(first.filled.iter().sum::<u32>(), mold_hits);
        for (mold, &got) in layout.molds.iter().zip(&first.filled) {
            assert!(got <= mold.size());
        }
    }
}

#[test]
fn alloy_boundaries_and_bed_lifecycle() {
    // 验证千分比闭区间端点判定为 Fine，端点外为 Soft / Brittle。
    let exact = Layout {
        key: "exact",
        copper: 90,
        pot: 10,
        good: (100, 100),
        molds: &[Mold {
            item: Some("test_ingot"),
            at: (1, 8),
            shape: &["#"],
        }],
    };
    let empty = Cut::default();
    assert_eq!(tin_permille(exact.copper, 10), 100);
    assert_eq!(pour(&exact, &empty, 10).alloy, Alloy::Fine);
    assert!(pour(&exact, &empty, 10).done());
    assert_eq!(pour(&exact, &empty, 9).alloy, Alloy::Soft);
    assert!(!pour(&exact, &empty, 9).done());
    assert_eq!(pour(&exact, &empty, 11).alloy, Alloy::Brittle);
    assert!(!pour(&exact, &empty, 11).done());

    let mut bed = tools();
    let count = bed.cut().count();
    assert!(count > 0 && bed.select(0) && bed.cut().count() == count);
    assert!(bed.dig((1, 8), false) && !bed.dig((1, 8), false));
    assert!(!bed.dig(SPOUT, false));
    bed.smooth();
    assert_eq!((bed.cut().count(), bed.layout_index(), bed.tin), (0, 0, 1));
}

#[test]
fn wire_text_roundtrip_and_invalid_inputs() {
    let limit_at: [Coord; 3] = [Coord::MIN, -5, Coord::MAX];
    let far: [Coord; 3] = [Coord::MIN, -5_000_000_000, Coord::MAX];
    for bed in winning_beds() {
        let short_text = bed_text(limit_at, &bed);
        assert!(short_text.len() <= 128, "len={}", short_text.len());
        assert_eq!(parse_bed(&short_text), Ok((limit_at, bed.clone())));
        assert_eq!(parse_bed(&bed_text(far, &bed)), Ok((far, bed)));
    }

    let valid = bed_text([0, 0, 0], &Bed::default());
    assert_eq!(parse_bed(&valid).unwrap(), ([0, 0, 0], Bed::default()));
    let cut_len = (usize::from(W) * usize::from(H)).div_ceil(6);
    let zeros = "0".repeat(cut_len);
    for case in [
        "0,0,0,0,1".to_owned(),
        format!("abc,0,0,0,1,{zeros}"),
        format!("99999999999999999999999,0,0,0,1,{zeros}"),
        format!("0,0,0,{},1,{zeros}", LAYOUTS.len()),
        format!("0,0,0,0,{},{zeros}", MAX_TIN + 1),
        format!("0,0,0,0,1,{}", "0".repeat(cut_len - 1)),
        format!("0,0,0,0,1,{zeros}0"),
        format!("0,0,0,0,1,/ {}", "0".repeat(cut_len - 2)),
        format!("0,0,0,0,1,{}{}", char::from(b'0' + 64), &zeros[1..]),
    ] {
        assert!(parse_bed(&case).is_err(), "should reject {case:?}");
    }

    // 挖在浇口 (0, 8) 或铸模 (8, 1) 上均须拒收。
    let mut spout_cut = vec![b'0'; cut_len];
    spout_cut[usize::from(SPOUT.1) * usize::from(W) / 6] = b'1';
    assert!(parse_bed(&format!(
        "0,0,0,0,1,{}",
        String::from_utf8(spout_cut).unwrap()
    ))
    .is_err());

    let mut mold_cut = vec![b'0'; cut_len];
    let idx = usize::from(W) + 8;
    mold_cut[idx / 6] = b'0' + (1 << (idx % 6));
    assert!(parse_bed(&format!(
        "0,0,0,0,1,{}",
        String::from_utf8(mold_cut).unwrap()
    ))
    .is_err());
}

#[test]
fn window_isolates_position_and_shares_book() {
    let a: [Coord; 3] = [Coord::MIN, 0, 10_000_000_000];
    let b: [Coord; 3] = [10_000_000_000, -1, Coord::MAX];
    let mut beds = Beds::default();
    beds.set(a, tools());
    beds.set(b, bell());
    assert!(beds.pour(a).done() && beds.pour(b).done());

    let win = window(&beds, a);
    assert_eq!(win[0], WINDOW);
    let decoded = read_window(&win).expect("prefix").expect("valid");
    assert_eq!(decoded.positions().collect::<Vec<_>>(), vec![a]);
    assert_eq!((decoded.get(a), decoded.get(b)), (tools(), Bed::default()));
    assert_eq!(decoded.learned(0), Some(&tools()));
    assert_eq!(decoded.learned(1), Some(&bell()));
    assert_eq!((read_window(&[]), read_window(b"M")), (None, None));
    assert!(read_window(&[WINDOW, 99]).unwrap().is_err());
}

#[test]
fn beds_save_book_and_decode_rejection() {
    let empty = Beds::default();
    assert!(empty.is_empty());
    assert_eq!(Beds::decode(&empty.encode()), Ok(empty));

    let p1: [Coord; 3] = [-10_000_000_000, 0, 0];
    let p2: [Coord; 3] = [10_000_000_000, 5, -5];
    let mut beds = Beds::default();
    beds.set(p2, bell());
    beds.set(p1, tools());
    assert_eq!(beds.positions().collect::<Vec<_>>(), vec![p1, p2]);
    assert!(beds.pour(p1).done());

    // 失败浇铸不覆盖已有手艺；设回默认砂床会从位置列表中移除。
    let mut bad = tools();
    bad.tin = 0;
    beds.set(p1, bad);
    assert!(!beds.pour(p1).done());
    assert_eq!(beds.learned(0), Some(&tools()));
    beds.set(p1, Bed::default());
    assert_eq!(beds.positions().collect::<Vec<_>>(), vec![p2]);

    // learn_from 补齐缺失配方，不覆盖已有配方。
    let mut other = Beds::default();
    let mut alt_tools = tools();
    alt_tools.dig((1, 1), true);
    other.set(p1, alt_tools);
    other.set(p2, bell());
    assert!(other.pour(p1).done() && other.pour(p2).done());
    beds.learn_from(&other);
    assert_eq!(beds.learned(0), Some(&tools()));
    assert_eq!(beds.learned(1), Some(&bell()));

    assert!(Beds::decode(&[]).is_err() && Beds::decode(&[2]).is_err());
    let zero_rows = [0u32; H as usize];
    let (mut oob, mut sp, mut md) = (zero_rows, zero_rows, zero_rows);
    oob[0] = 1 << W;
    sp[usize::from(SPOUT.1)] = 1 << SPOUT.0;
    md[1] = 1 << 8;
    for bad_bytes in [
        raw_bed_save(LAYOUTS.len() as u8, 0, &zero_rows),
        raw_bed_save(0, (MAX_TIN + 1) as u8, &zero_rows),
        raw_bed_save(0, 1, &oob),
        raw_bed_save(0, 1, &sp),
        raw_bed_save(0, 1, &md),
    ] {
        assert!(Beds::decode(&bad_bytes).is_err());
    }

    // 手艺簿里放入浇不成的空砂床必须被拒收。
    let mut w = Writer::new();
    w.u8(1).u32(0).u32(1).u8(0).u8(1);
    zero_rows.iter().for_each(|r| {
        w.u32(*r);
    });
    assert!(Beds::decode(&w.finish()).is_err());
}
