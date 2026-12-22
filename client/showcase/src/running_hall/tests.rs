//! 样板厂房逐座试搭，并核对占地互不重叠。

use super::*;

/// 占地：厂房、墙外管线和造型一起，水平方向的两个对角。
fn footprint(sample: &Sample) -> [BlockPos; 2] {
    let mut ends = vec![[0; 3], sample.print().last];
    ends.extend(sample.parts.iter().map(|p| p.0));
    ends.extend(sample.yard.iter().flat_map(|&(a, b, _)| [a, b]));
    let end = |pick: fn(i32, i32) -> i32| {
        let all = ends.iter().copied();
        let far = all.reduce(|a, b| [0, 1, 2].map(|i| pick(a[i], b[i])));
        sample.at(far.unwrap())
    };
    [end(i32::min), end(i32::max)]
}

#[test]
fn samples_do_not_stand_on_each_other() {
    for (i, a) in ALL.iter().enumerate() {
        for b in &ALL[i + 1..] {
            let ([a0, a1], [b0, b1]) = (footprint(a), footprint(b));
            let apart = a1.x < b0.x || b1.x < a0.x || a1.z < b0.z || b1.z < a0.z;
            assert!(apart, "{} 和 {} 占地重叠", a.id, b.id);
        }
    }
}

/// 搭出来就能成形、达标、出货，路上也真有车；搬空成品后还会接着出。
#[test]
fn every_sample_runs_and_carts_are_on_the_move() {
    for sample in ALL {
        let name = format!("mw-hall-{}-{}", sample.id, std::process::id());
        let dir = std::env::temp_dir().join(name);
        let mut game = crate::campus::open(&dir).unwrap();
        let report = sample.build(&mut game).unwrap();
        assert!(!report.failed(), "{report:?}");
        let mut most = 0;
        for _ in 0..20 {
            advance_ms(&mut game, 500);
            most = most.max(game.carts().len());
        }
        assert!(most > 0, "{report:?}");
        let lines = sample.verify(&mut game).unwrap();
        assert!(lines.iter().all(|l| l.starts_with("ok")), "{lines:?}");
        drop(game);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
