//! 同一条路线逐次与整图取样对照，检查接缝、水边和实际调用次数，无需图形设备。

use mw_horizon::{Bed, Cell, Field, Tree, CELL, SIZE};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

// 海岸斜穿新旧图的交界，小村整平地块横跨初始图的东边界，外面散布树冠。
fn landscape(x: i64, z: i64) -> Cell {
    let village = (x - 2048).abs() <= 27 && z.abs() <= 35;
    let coast = (x + 3 * z).rem_euclid(257);
    let water = (!village && coast < 100).then(|| Bed {
        depth: (100 - coast) as u8,
        color: [x as u8, 121, z as u8],
        tone: (x.div_euclid(32) + z.div_euclid(12)).rem_euclid(4) as u8,
    });
    let top = if village {
        70.
    } else if water.is_some() {
        62.7
    } else if (x - z).rem_euclid(20) == 0 {
        84.
    } else {
        63. + (coast % 13) as f32
    };
    Cell {
        top,
        color: [z as u8, if village { 240 } else { 140 }, x as u8],
        water,
        tree: ((x + z).rem_euclid(28) == 0).then_some(Tree {
            rise: 9,
            thick: 4,
            pointed: x > z,
            nudge: [true, false],
            color: [x as u8, 90, 40],
        }),
    }
}

fn compare(actual: &Field, expected: &Field) {
    assert_eq!(actual.origin, expected.origin);
    assert_eq!(actual.wet, expected.wet);
    assert_eq!(actual.bounds.len(), expected.bounds.len());
    for (level, (a, e)) in actual.bounds.iter().zip(&expected.bounds).enumerate() {
        assert_eq!(a.len(), e.len(), "高度上界第 {level} 层的大小");
        let mismatch = a.iter().zip(e).position(|(a, e)| a != e);
        assert_eq!(mismatch, None, "高度上界第 {level} 层");
    }
    // 数组有百万个元素，失败时只打印第一个出错的格子。
    for i in 0..SIZE * SIZE {
        assert_eq!(actual.ground[i], expected.ground[i], "高度 {i}");
        assert_eq!(actual.trees[i], expected.trees[i], "树 {i}");
        assert_eq!(actual.colors[i], expected.colors[i], "颜色 {i}");
        assert_eq!(actual.beds[i], expected.beds[i], "水底 {i}");
        assert_eq!(actual.waters[i], expected.waters[i], "水色 {i}");
    }
}

// 独立逐点计数，覆盖四边、前缀行首次回绕和后续回绕。仅凭两次组图对比发现不了共用算法的错误。
fn check_water(field: &Field) {
    let coord = |i: usize| i as i64 * i64::from(CELL) + i64::from(CELL) / 2;
    let span = |i: usize| i.saturating_sub(14)..(i + 15).min(SIZE);
    for z in [0, 13, 14, 15, 16, 29, 30, 31, 239, 510, SIZE - 15, SIZE - 1] {
        for x in [0, 14, 500, SIZE - 15, SIZE - 1] {
            let mut tones = [0usize; 4];
            for j in span(z) {
                for i in span(x) {
                    let sample = landscape(field.origin[0] + coord(i), field.origin[1] + coord(j));
                    if let Some(bed) = sample.water {
                        tones[bed.tone as usize] += 1;
                    }
                }
            }
            let wet = tones.iter().sum();
            let fraction =
                |n: usize, total: usize| (n as f32 / total.max(1) as f32 * 255.).round() as u8;
            let [_, r, g, b] = tones.map(|n| fraction(n, wet));
            let alpha = fraction(wet, span(x).len() * span(z).len());
            assert_eq!(field.waters[z * SIZE + x], [r, g, b, alpha], "({x}, {z})");
        }
    }
}

#[test]
fn only_exposed_strips_are_sampled_and_the_whole_field_matches() {
    const ALL: usize = SIZE * SIZE;
    let mut sampler = Field::sampler();
    let far = 68_719_476_736;
    let diagonal = ALL - (SIZE - 100) * (SIZE - 101);
    for (center, expected_calls) in [
        ([0, 0], ALL),
        ([400, 0], 102_400),
        ([0, -404], diagonal),
        ([400, 0], diagonal),
        ([400, -400], 102_400),
        ([400, 0], 102_400),
        ([-1, 403], diagonal),
        ([-1, 403], 0),
        ([far, -far], ALL),
        ([far + 400, -far - 404], diagonal),
        ([far + 4496, -far - 404], ALL),
    ] {
        let origin = Field::origin_around(center);
        let calls = AtomicUsize::new(0);
        let field = sampler.recenter(origin, |x, z| {
            calls.fetch_add(1, Ordering::Relaxed);
            landscape(x, z)
        });
        assert_eq!(calls.into_inner(), expected_calls, "中心 {center:?}");
        compare(&field, &Field::build(origin, landscape));
        if center == [400, 0] {
            check_water(&field);
        }
    }
    // 格子中心不再对齐，原来的样本全部失效。
    let origin = [far + 1, -far];
    let calls = AtomicUsize::new(0);
    let field = sampler.recenter(origin, |x, z| {
        calls.fetch_add(1, Ordering::Relaxed);
        landscape(x, z)
    });
    assert_eq!(calls.into_inner(), ALL);
    compare(&field, &Field::build(origin, landscape));
    drop(sampler);

    // 换世界时后台线程重建，同一原点也不得沿用任何旧格。
    let mut other = Field::sampler();
    let flat = |_, _| Cell {
        top: 32.,
        color: [31, 42, 50],
        water: None,
        tree: None,
    };
    compare(&other.recenter(origin, flat), &Field::build(origin, flat));
    if std::env::var_os("MW_HORIZON_TIMING").is_some() {
        measure();
    }
}

#[test]
fn interrupted_windows_keep_complete_rows_and_discard_partial_writes() {
    const ALL: usize = SIZE * SIZE;
    let mut sampler = Field::sampler();
    let far = 68_719_476_736;
    let home = Field::origin_around([-far, far]);
    let east = Field::origin_around([-far + 400, far]);
    let next = Field::origin_around([-far + 800, far - 404]);
    let calls = AtomicUsize::new(0);
    let counted = |x, z| {
        calls.fetch_add(1, Ordering::Relaxed);
        landscape(x, z)
    };
    let take = || calls.swap(0, Ordering::Relaxed);
    // 冷启动中断后继续，最多丢掉每个线程尚未提交的一行。
    assert!(sampler
        .recenter_until(home, || calls.load(Ordering::Relaxed) >= 8192, counted)
        .is_none());
    let partial = take();
    assert!((8192..8192 + 8 * 32).contains(&partial));
    compare(
        &sampler.recenter(home, counted),
        &Field::build(home, landscape),
    );
    assert!((ALL..=ALL + 8 * SIZE).contains(&(partial + take())));

    // 横移刚开始便折返，所有旧行必须完好，不能再采任何格。
    assert!(sampler
        .recenter_until(east, || calls.load(Ordering::Relaxed) > 0, counted)
        .is_none());
    let turn = take();
    assert!((1..=8 * 32).contains(&turn));
    compare(
        &sampler.recenter(home, counted),
        &Field::build(home, landscape),
    );
    assert_eq!(take(), 0);

    // 中途继续向东并跨过循环行边界，再回到起点。每张交付图都与全量一致。
    assert!(sampler
        .recenter_until(east, || calls.load(Ordering::Relaxed) >= 4096, counted)
        .is_none());
    let interrupted = take();
    compare(
        &sampler.recenter(next, counted),
        &Field::build(next, landscape),
    );
    let direct = ALL - (SIZE - 200) * (SIZE - 101);
    let spent = interrupted + take();
    assert!((direct..=direct + 4096 + 8 * 32).contains(&spent));
    let sequential = 100 * SIZE + ALL - (SIZE - 100) * (SIZE - 101);
    assert!(spent < sequential);
    eprintln!("横移折返采样 {turn}，连续横移采样 {spent}，依次完成两次换图需 {sequential}");
    compare(
        &sampler.recenter(home, counted),
        &Field::build(home, landscape),
    );
    assert_eq!(take(), direct);
}

#[test]
fn cancelled_assembly_can_reuse_all_samples_on_retry() {
    let mut sampler = Field::sampler();
    let origin = Field::origin_around([-404, 4200]);
    let first = sampler.recenter(origin, landscape);
    let checks = AtomicUsize::new(0);
    let expired = || checks.fetch_add(1, Ordering::Relaxed) >= 10;
    let no_sample = |_, _| panic!("同一窗口无需再次取样");
    assert!(sampler.recenter_until(origin, expired, no_sample).is_none());
    compare(&sampler.recenter(origin, no_sample), &first);
}

// 只量合成地形的后台换图，包括整张水色邻域计算，不把计数器和对照耗时算进去。
fn measure() {
    let mut sampler = Field::sampler();
    let mut full = Duration::ZERO;
    let mut reused = Duration::ZERO;
    drop(sampler.recenter(Field::origin_around([0, 0]), landscape));
    for i in 1..=6 {
        let origin = Field::origin_around([400 * i, 0]);
        let start = Instant::now();
        let first = sampler.recenter(origin, landscape);
        reused += start.elapsed();
        let start = Instant::now();
        let second = Field::build(origin, landscape);
        full += start.elapsed();
        compare(&first, &second);
    }
    eprintln!("合成地形，单轴每次前进 400 方块，共 6 次，复用 {reused:?}，全量 {full:?}，每格 {CELL} 方块");
}
