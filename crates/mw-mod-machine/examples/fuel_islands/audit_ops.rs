//! 从 `main` 拆出：`audit`、`run`。

use super::*;

// 沿用区域工场的逐秒摘要。燃料另按每台实际消耗核对，便于比较两种供给。
pub(super) fn audit(shop: &Workshop, pool: Option<&SimPool>, case: Case, hash: &mut u64) {
    let Case { kind, mixed, dry } = case;
    let plant = &shop.factory.plant;
    let now = plant.now_ms();
    let flows = plant.flows();
    assert_eq!(flows.source_out.len(), COUNT);
    assert_eq!(flows.loads.len(), COUNT);
    // 在制设备先申请，恰在本时刻完成并重新开工的设备排在后面。
    let draw = |i| if dry && i == 0 { 0 } else { watts(i, mixed) };
    let starting = |i: &usize| (dry && *i == 0) || now % PERIODS[i % PERIODS.len()] == 0;
    let order = (0..COUNT)
        .filter(|i| !starting(i))
        .chain((0..COUNT).filter(starting));
    for (i, (load, machine)) in flows.loads.iter().zip(order).enumerate() {
        assert_eq!(load.id, i);
        assert_eq!(load.granted, draw(machine));
    }
    for (i, &power) in flows.source_out.iter().enumerate() {
        assert_eq!(power, draw(i));
        mix(hash, power);
    }
    let mut rows = Vec::new();
    shop.read_production_into(1, 2, pool, &mut rows);
    assert_eq!(rows.len(), COUNT);
    for (i, row) in rows.iter().enumerate() {
        let period = PERIODS[i % PERIODS.len()];
        let done = now / period;
        assert_eq!(row.id, i);
        if dry && i == 0 {
            assert_eq!(plant.grid().fuel(i), 0);
            assert_eq!(
                (row.energy_used, row.next_seq, row.remaining_batches),
                (0, 0, STOCK.into())
            );
            assert_eq!((row.input, row.output), (STOCK, 0));
            continue;
        }
        let draw = watts(i, mixed);
        assert_eq!(row.energy_used, now * draw);
        if kind == SourceKind::Fuel {
            // 3、6、9 秒的核账均在补给前。
            let supplied = TANK + ((now - 1) / 3_000) * 3_000 * draw;
            assert_eq!(plant.grid().fuel(i) + row.energy_used, supplied);
        }
        assert_eq!(row.next_seq, done + 1);
        assert_eq!(row.remaining_batches, u64::from(STOCK) - done - 1);
        assert_eq!(u64::from(row.input), row.remaining_batches);
        assert_eq!(u64::from(row.output), done);
        for value in [
            row.energy_used,
            row.next_seq,
            row.remaining_batches,
            u64::from(row.input),
            u64::from(row.output),
        ] {
            mix(hash, value);
        }
        if now == 11_000 {
            let m = plant.machine(i);
            assert_eq!(m.input.count(1), row.input);
            assert_eq!(m.output.count(2), row.output);
            let state = m.capture();
            assert_eq!(state.energy_used, row.energy_used);
            assert_eq!(state.next_seq, row.next_seq);
            assert_eq!(state.batches.len(), 1);
            assert_eq!(state.batches[0].progress_ms, now % period);
        }
    }
    mix(hash, now);
}

pub(super) fn run(case: Case, threads: usize, hz: u64, stages: bool, full: bool) -> u64 {
    let Case { kind, mixed, dry } = case;
    let pool = (threads > 1).then(|| SimPool::new(threads).unwrap());
    let pool = pool.as_ref();
    let mut shop = build(case);
    let fuel = kind == SourceKind::Fuel;
    let mut rows = Vec::new();
    let mut cold = 0;
    let mut hash = 0xcbf29ce484222325;
    let mut hits = 0;
    let frames = 10 * hz;
    let mut times = Vec::with_capacity(frames as usize);
    let mut totals = [0u64; 4];
    for frame in 0..hz + frames {
        if fuel && frame > 0 && frame % (3 * hz) == 0 {
            let grid = shop.factory.plant.grid_mut();
            for i in usize::from(dry)..COUNT {
                let refill = watts(i, mixed) * 3_000;
                assert_eq!(grid.fuel(i), TANK - refill);
                grid.add_fuel(i, refill);
            }
        }
        let target = (frame + 1) * 1000 / hz;
        let dt = target - shop.now_ms();
        let start = Instant::now();
        if stages {
            let mut last = start;
            shop.advance_scheduled(dt, pool, |phase| {
                let t = Instant::now();
                let elapsed = (t - last).as_nanos() as u64;
                last = t;
                let i = match phase {
                    "industry.orders" => 0,
                    "industry.solve" => 1,
                    "industry.event_limits" => 2,
                    "industry.advance" => 3,
                    _ => return,
                };
                if frame >= hz {
                    totals[i] += elapsed;
                }
            })
            .unwrap();
        } else {
            shop.advance_scheduled(dt, pool, |_| {}).unwrap();
        }
        if full {
            shop.read_production_into(1, 2, pool, &mut rows);
            std::hint::black_box(&rows);
        }
        let elapsed = start.elapsed().as_nanos() as u64;
        if frame == 0 {
            cold = elapsed;
        } else if frame >= hz {
            times.push(elapsed);
        }
        hits += usize::from(shop.factory.plant.district_stats().is_some());
        if (frame + 1) % hz == 0 {
            assert_eq!(shop.now_ms(), target);
            audit(&shop, pool, case, &mut hash);
        }
    }
    times.sort_unstable();
    let avg = times.iter().sum::<u64>() as f64 / frames as f64;
    let p99 = times[(times.len() * 99).div_ceil(100) - 1];
    let max = times.last().unwrap();
    let supply = if dry {
        "dry"
    } else if fuel {
        "fuel"
    } else {
        "free"
    };
    print!("{supply},{threads},{hz},{hz},{frames},{hits},{avg:.2},{p99},{max},{hash:016x},{cold},{full},{mixed}");
    for total in totals {
        if stages {
            print!(",{:.2}", total as f64 / frames as f64);
        } else {
            print!(",");
        }
    }
    println!();
    hash
}
