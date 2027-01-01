//! `mw-oredist` 萃取周期、批量钻机、矿床查询、勘测桥接与校验接线集成测试。
//!
//! 仅使用纯整数确定性逻辑与内置区域表，不依赖墙钟、多线程、文件系统或网络。

use mw_oredist::bulk_drill::BulkDrill;
use mw_oredist::extractor::{blocks_by, medium_milli, round, DepKind};
use mw_oredist::extractor_cycle::{Cycle, MAX_CYCLE_BLOCKS};
use mw_oredist::survey_bridge::{
    bridge_v2_to_deposits, core_log_column, hammer_sample, strike_dir_index, triangulate_seismic,
    SeismicPing, STRIKE_WORDS,
};
use mw_oredist::world_ore::{scan, scan_veins};
use mw_oredist::{
    builtin_tables, deposits_in_rect, validate_tables, vein_deposits_in_rect, RegionDeposits,
    DEPOSIT_CELL,
};
use mw_worldgen::ores::DepositSource;
use mw_worldgen::palette::BlockId;
use mw_worldgen::terrain::{HeightSource, LayeredTerrain};
use std::collections::BTreeMap;

#[test]
fn extractor_round_into_cycle_conserves_weights_and_resumes() {
    let tables = builtin_tables().unwrap();
    let home = tables.iter().find(|t| t.region == "home").unwrap();
    let kinds: Vec<DepKind> = home.kinds.iter().take(2).map(DepKind::from).collect();
    let target = kinds[0].comp[0].0.clone();

    let only_first = round(&kinds, &[true, false], Some("not_in_surveyed"));
    assert_eq!(only_first, kinds[0].comp);
    let boosted = round(&kinds, &[true, true], Some(&target));
    let raw = round(&kinds, &[true, true], None);
    let boosted_w = boosted.iter().find(|(n, _)| n == &target).unwrap().1;
    let raw_w = raw.iter().find(|(n, _)| n == &target).unwrap().1;
    assert_eq!(boosted_w, raw_w + 5);

    let components: Vec<(u32, u32)> = boosted
        .iter()
        .enumerate()
        .map(|(i, (_, w))| (i as u32 + 1, *w))
        .collect();
    let total: u64 = components.iter().map(|&(_, w)| u64::from(w)).sum();
    let mut cycle = Cycle::new(components.clone()).unwrap();

    let mut counts: BTreeMap<u32, u32> = BTreeMap::new();
    for _ in 0..total {
        let item = cycle.next_item().unwrap();
        *counts.entry(item).or_default() += 1;
        cycle.commit();
    }
    assert_eq!(cycle.cursor(), 0);
    for (id, w) in &components {
        assert_eq!(counts.get(id).copied(), Some(*w));
    }

    // 游标恢复与边界拒收
    let mid = (total / 2) as u32;
    let mut resumed = Cycle::new(components).unwrap();
    assert!(!resumed.restore_cursor(total as u32));
    assert!(resumed.restore_cursor(mid));
    assert_eq!(resumed.cursor(), mid);

    let mut at_mid = cycle;
    for _ in 0..mid {
        at_mid.commit();
    }
    assert_eq!(resumed.next_item(), at_mid.next_item());

    let mut empty = Cycle::new(vec![]).unwrap();
    assert_eq!(empty.next_item(), None);
    assert!(empty.restore_cursor(0));
    assert!(!empty.restore_cursor(1));
    assert!(Cycle::new(vec![(1, 0)]).is_none());
    assert!(Cycle::new(vec![(1, MAX_CYCLE_BLOCKS as u32 + 1)]).is_none());

    // 非法能级与介质溢出饱和
    assert_eq!(blocks_by(0, 10_000), 0);
    assert_eq!(blocks_by(5, 10_000), 0);
    assert_eq!(blocks_by(8, 10_000), 0);
    assert_eq!(blocks_by(6, 5_999), 2);
    assert_eq!(blocks_by(7, 5_999), 5);
    assert_eq!(medium_milli(u64::MAX), u64::MAX);
}

#[test]
fn extractor_round_feeds_bulk_drill_with_step_invariance() {
    let tables = builtin_tables().unwrap();
    let far = tables.iter().find(|t| t.region == "far").unwrap();
    let kinds: Vec<DepKind> = far.kinds.iter().map(DepKind::from).collect();
    let flags = vec![true; kinds.len()];
    let weights: Vec<u32> = round(&kinds, &flags, None)
        .into_iter()
        .map(|(_, w)| w)
        .collect();
    assert!(!weights.is_empty());

    let steps = [13_u64, 97, 251, 1_009, 613, 1_777, 4_017];
    let total_dt: u64 = steps.iter().sum();

    let mut whole = BulkDrill::new(2, &weights).unwrap();
    let whole_out = whole.advance(total_dt, u64::MAX);

    let mut stepped = BulkDrill::new(2, &weights).unwrap();
    let mut sum = vec![0_u64; weights.len()];
    for dt in steps {
        let batch = stepped.advance(dt, u64::MAX);
        for (acc, n) in sum.iter_mut().zip(batch) {
            *acc += n;
        }
    }
    assert_eq!(sum, whole_out);
    assert_eq!(stepped, whole);
    assert_eq!(sum.iter().sum::<u64>(), stepped.produced());

    // 缓冲受限不丢余数，恢复后续跑一致
    let mut capped = BulkDrill::new(1, &weights).unwrap();
    let partial = capped.advance(1_234, 100);
    assert_eq!(partial.iter().sum::<u64>(), 100);
    let mut back =
        BulkDrill::restore(1, &weights, capped.produced(), capped.carry_milli()).unwrap();
    assert_eq!(back.advance(500, u64::MAX), capped.advance(500, u64::MAX));
    assert_eq!(back, capped);
}

#[test]
fn deposits_query_64bit_far_coords_and_split_window_determinism() {
    let tables = builtin_tables().unwrap();
    let near = tables.iter().find(|t| t.region == "near").unwrap();
    let terrain = LayeredTerrain::default();
    let src = RegionDeposits::standard(near, &|_| Some(BlockId(1))).unwrap();

    for base in [1_000_000_000_000_i64, -1_000_000_000_000_i64] {
        let mid_x = base + DEPOSIT_CELL * 4;
        let rect = [
            base,
            base - DEPOSIT_CELL * 4,
            base + DEPOSIT_CELL * 8,
            base + DEPOSIT_CELL * 4,
        ];
        let full = src.anchors_in(42, &terrain, rect[0], rect[1], rect[2], rect[3]);
        assert!(!full.is_empty());

        let left = src.anchors_in(42, &terrain, rect[0], rect[1], mid_x - 1, rect[3]);
        let right = src.anchors_in(42, &terrain, mid_x, rect[1], rect[2], rect[3]);
        let mut combined = [left, right].concat();
        combined.sort_by_key(|d| (d.z.div_euclid(DEPOSIT_CELL), d.x.div_euclid(DEPOSIT_CELL)));
        assert_eq!(combined, full);

        for d in &full {
            let k = &src.kinds()[d.kind];
            assert!((rect[0]..=rect[2]).contains(&d.x));
            assert!((rect[1]..=rect[3]).contains(&d.z));
            assert!((k.y_min..=k.y_max).contains(&d.y));
            assert!(d.y <= terrain.surface(42, d.x, d.z) - 4);
        }

        let infos = deposits_in_rect(near, 42, &terrain, rect).unwrap();
        let veins = vein_deposits_in_rect(near, 42, &terrain, rect).unwrap();
        assert_eq!(infos.len(), full.len());
        assert_eq!(veins.len(), full.len());
        for ((d, info), vein) in full.iter().zip(&infos).zip(&veins) {
            assert_eq!(info.center, [d.x, d.y, d.z]);
            assert_eq!(info.root, [d.x, d.y, d.z]);
            assert_eq!(vein.base, *info);
        }
    }

    // 接近 i64::MAX 的窗口不 panic
    let edge = i64::MAX - 200;
    let _ = src.anchors_in(7, &terrain, edge, edge, i64::MAX, i64::MAX);
}

#[test]
fn survey_bridge_wires_vein_queries_and_far_coord_seismic() {
    let tables = builtin_tables().unwrap();
    let home = tables.iter().find(|t| t.region == "home").unwrap();
    let terrain = LayeredTerrain::default();
    let base = 50_000_000_000_i64;
    let rect = [base - 256, base - 256, base + 256, base + 256];
    let veins = vein_deposits_in_rect(home, 9, &terrain, rect).unwrap();
    assert!(!veins.is_empty());

    let origin = veins[0].base.center;
    let deps = bridge_v2_to_deposits(&veins);
    for tier in [1_u8, 2, 3] {
        let plain = scan(tier, origin, &deps);
        let ext = scan_veins(tier, origin, &veins);
        assert_eq!(plain.len(), ext.len());
        for (a, b) in plain.iter().zip(&ext) {
            assert_eq!(a.center, b.base.center);
            assert_eq!(a.main, b.base.main);
        }
    }

    let sample = hammer_sample(&veins[0], 250, false);
    assert_eq!(
        sample.strike_word,
        STRIKE_WORDS[usize::from(strike_dir_index(veins[0].axis))]
    );

    // 岩芯切片数量钳制到 1..=32，且深度单调递减
    assert_eq!(core_log_column(&veins[0], 0).len(), 1);
    let cols = core_log_column(&veins[0], 100);
    assert_eq!(cols.len(), 32);
    for pair in cols.windows(2) {
        assert!(pair[0].y_top >= pair[1].y_top);
        assert!(pair[0].y_bot >= pair[1].y_bot);
    }

    // 远坐标微震三角定位无溢出且可复现
    let target = [base + 24, 30_i64, base - 18];
    let dist = |p: [i64; 3]| -> u64 {
        let dx = i128::from(p[0] - target[0]);
        let dy = i128::from(p[1] - target[1]);
        let dz = i128::from(p[2] - target[2]);
        (dx * dx + dy * dy + dz * dz).isqrt() as u64
    };
    let single = [SeismicPing {
        origin: [base, 50, base],
        distance: dist([base, 50, base]),
    }];
    assert_eq!(triangulate_seismic(&single), None);

    let pings = [
        SeismicPing {
            origin: [base, 50, base],
            distance: dist([base, 50, base]),
        },
        SeismicPing {
            origin: [base + 48, 50, base],
            distance: dist([base + 48, 50, base]),
        },
        SeismicPing {
            origin: [base + 24, 50, base - 48],
            distance: dist([base + 24, 50, base - 48]),
        },
    ];
    let est = triangulate_seismic(&pings).unwrap();
    assert!((est[0] - target[0]).abs() <= 2);
    assert!((est[1] - target[1]).abs() <= 2);
    assert!((est[2] - target[2]).abs() <= 2);
    assert_eq!(triangulate_seismic(&pings), Some(est));
}

#[test]
fn validation_rejects_invalid_region_and_deposit_configs() {
    let all = builtin_tables().unwrap();
    let has_err = |tables: &[mw_oredist::RegionTable], needle: &str| {
        assert!(
            validate_tables(tables).iter().any(|e| e.contains(needle)),
            "expected error containing {needle:?}, got {:?}",
            validate_tables(tables)
        );
    };

    let mut dup = all.clone();
    dup.push(all[0].clone());
    has_err(&dup, "重复登记");

    let mut bad_level = all.clone();
    bad_level[0].pass_level = Some(2);
    has_err(&bad_level, "通行等级不匹配");

    let mut reef_kind = all.clone();
    reef_kind[4].kinds.push(all[0].kinds[0].clone());
    has_err(&reef_kind, "不得设置地面矿床");

    let mut bad_home_root = all.clone();
    bad_home_root[0].kinds[0].root = 9;
    has_err(&bad_home_root, "超出范围");

    let mut bad_foreign_root = all.clone();
    bad_foreign_root[1].kinds[0].root = 2;
    has_err(&bad_foreign_root, "超出范围");

    let mut bad_outcrop = all.clone();
    bad_outcrop[0].kinds[0].outcrop = Some("BadName".into());
    has_err(&bad_outcrop, "露头方块名或列数无效");

    let mut bad_bands = all.clone();
    bad_bands[0].bands.deep.1 = bad_bands[0].bands.mid.0;
    has_err(&bad_bands, "深度带为空或相互重叠");

    // RegionDeposits 参数校验
    assert!(RegionDeposits::from_table(&all[0], &|_| Some(BlockId(1)), 96, -1, 50).is_err());
    assert!(RegionDeposits::from_table(&all[0], &|_| Some(BlockId(1)), 32, 16, 50).is_err());
    assert!(RegionDeposits::from_table(&all[0], &|_| Some(BlockId(1)), 96, 16, 101).is_err());
}
