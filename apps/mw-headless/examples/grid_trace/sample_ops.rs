//! 从 `grid_trace` 拆出：`sample`、`summarize`、`native_tail_matches_guards_when_waiting_machines_start`。

use super::*;

pub(in super::super) fn sample(
    case: &Workload,
    start_ms: u64,
    page_size: usize,
    pool: &ThreadPool,
    round: usize,
    phase: &str,
    scan: Scan,
) -> (Plant, Timing) {
    let setup = Instant::now();
    let mut plant = case.build();
    let mut setup_ns = setup.elapsed().as_nanos();
    let threads = pool.current_num_threads();
    pool.install(|| {
        if start_ms > 0 {
            let window = Instant::now();
            plant.advance_parallel(start_ms, &Pages, page_size).unwrap();
            setup_ns += window.elapsed().as_nanos();
        }
        let timer = Trace::new();
        let start = Instant::now();
        let stats = plant.advance_parallel(case.target_ms, &timer, page_size).unwrap();
        let timing = Timing::finish(&plant, setup_ns, start.elapsed().as_nanos(), scan);
        assert_eq!(stats.fallback_solves, 0);
        assert_eq!(stats.radial_solves, 0);
        assert_eq!(stats.star_solves, u64::from(start_ms == 0) + u64::from(case.target_ms == 60_000));
        println!(
            "{phase} round={round} threads={threads} {timing} star_solves={} fallback_solves={} skipped_ms={} pages_ns={}",
            stats.star_solves, stats.fallback_solves, stats.skipped_ms, timer.finish()
        );
        (plant, timing)
    })
}

pub(in super::super) fn summarize(samples: [Vec<Timing>; 4]) {
    let mut single = 0.0;
    let mut single_total = 0.0;
    for (times, threads) in samples.iter().zip(super::super::THREADS) {
        let stats = |field: fn(&Timing) -> u128| {
            let mut values: Vec<_> = times.iter().map(field).collect();
            values.sort_unstable();
            let n = values.len();
            let median = (values[(n - 1) / 2] + values[n / 2]) as f64 / 2.0;
            (values[0], median, values[n - 1])
        };
        let (min, median, max) = stats(|t| t.ns);
        // 先在每轮内合计推进和读取，再取中位数。
        let total = stats(Timing::advance_scan_ns).1;
        if threads == 1 {
            single = median;
            single_total = total;
        }
        let speedup = single / median;
        let total_speedup = single_total / total;
        println!(
            "summary threads={threads} median_advance_scan_ns={total} advance_scan_speedup={total_speedup:.3} advance_scan_efficiency={:.3} min_ns={min} median_ns={median} max_ns={max} speedup={speedup:.3} efficiency={:.3} median_setup_ns={} median_scan_ns={}",
            total_speedup / threads as f64, speedup / threads as f64, stats(|t| t.setup_ns).1, stats(|t| t.scan_ns).1
        );
    }
}

#[test]
fn native_tail_matches_guards_when_waiting_machines_start() {
    let case = Workload {
        machines: 513,
        powered: 384,
        target_ms: 60_000,
    };
    let reference = baseline(&case, 1, Scan::Serial);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .unwrap();
    let (plant, timing) = sample(&case, 1, 128, &pool, 1, "check", Scan::Native);
    assert_eq!(timing.snapshot, "owned");
    assert_eq!(timing.checksum, Some(read(&reference, 0..case.machines)));
    let rows = plant.production_snapshot(1, 2);
    for (index, row) in rows.iter().enumerate() {
        assert_eq!(row.id, index);
        assert_eq!(row.next_seq, if index < case.powered { 60 } else { 1 });
    }
    case.verify(&plant, Some(&reference), timing.checksum);
}
