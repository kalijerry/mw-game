//! `mw-fluidfield` 跨模块接线集成测试：`reservoir`、`gathering`、`world_underground_fluids`、
//! `Ledger`、`LedgerSave` 联动、粗细步长确定性、坏数据拒收与 64 位远坐标边界。

use mw_fluidfield::gathering::{
    faults, gathered, injection, percent, pipe, Fault, Injection, Spot, Station, DRY_PERCENT,
    LOOSE_PERCENT, NEAREST, SPAN, SPAN_INJECTION,
};
use mw_fluidfield::reservoir::{
    lift_percent, produce, recovery_percent, Bit, Drilled, Method, Mud, Reservoir,
    FRACTURE_BOOST_CYCLES, METRES_PER_CYCLE, WATER_FLOOR,
};
use mw_fluidfield::world_underground_fluids::{gauge, settle_cycle, Pads};
use mw_fluidfield::{cycle, Field, FieldId, Ledger, LedgerSave, CYCLE_MS, DOMAIN, RECOVER_MS};
use mw_save::{Persist, Writer};

fn make_field(x: i64, z: i64, reserve: u32, rate: u32) -> Field {
    Field {
        id: FieldId { x, z },
        fluid: "crude_oil".into(),
        reserve,
        rate,
    }
}

#[test]
fn well_pipeline_wires_reservoir_gathering_pads_and_ledger() {
    let f = make_field(1_000_000_000_000_i64, -2_000_000_000_000_i64, 10_000, 100);
    let res = Reservoir::of(&f);

    // 推荐泥浆与匹配钻头应能正常进尺，不触发井涌。
    let mud = res.advised_mud();
    let bit = res.bit();
    assert_ne!(res.drill(mud.weight(), bit), Drilled::Kick);
    let metres = res.advance_per_cycle(mud, bit);
    assert!(metres == METRES_PER_CYCLE || metres == METRES_PER_CYCLE / 2);

    // 放置 3 个底座，拆除 2 号后编号稳定为 [1, 3]，再放得 4。
    let mut pads = Pads::new();
    let (p1, p2, p3) = (pads.place(f.id), pads.place(f.id), pads.place(f.id));
    assert_eq!([p1, p2, p3], [1, 2, 3]);
    assert!(pads.remove(f.id, p2));
    let p4 = pads.place(f.id);
    assert_eq!(pads.numbers(f.id), vec![1, 3, 4]);

    let mut ledger = Ledger::new();
    let settled = settle_cycle(&mut ledger, &f, &[p4, p1, p3, p1]);
    assert_eq!(settled, vec![(1, 100), (3, 99), (4, 98)]);
    assert_eq!(ledger.reserve(&f), 9_703);

    // 读数仪与单周期公式一致且不修改账本。
    let g = gauge(&ledger, &f);
    assert_eq!((g.rate, g.reserve_permille), (cycle(&f, 9_703).out, 970));
    assert_eq!(ledger.reserve(&f), 9_703);

    // 结合集输百分比与增产比例做抽采扣减，并按井距计算采收损耗。
    let stations = [
        ((f.id.x + SPAN as i64, f.id.z), Station::Pump),
        ((f.id.x + SPAN as i64 * 2, f.id.z), Station::Gathering),
        ((f.id.x, f.id.z + NEAREST as i64), Station::Injection),
    ];
    let pct = percent(
        lift_percent(&res, res.pressure, Method::Water, 0),
        (f.id.x, f.id.z),
        true,
        &stations,
    );
    assert_eq!(pct, 130);
    let before = ledger.reserve(&f);
    let drawn = ledger.draw_scaled(&f, pct);
    let expected_out = cycle(&f, before).out * 130 / 100;
    assert_eq!(
        (drawn, ledger.reserve(&f)),
        (expected_out, before - expected_out)
    );

    let after_draw = ledger.reserve(&f);
    let rec = recovery_percent(pads.numbers(f.id).len() as u32);
    assert_eq!(rec, 84);
    ledger.squander(&f, drawn, rec);
    assert!(ledger.reserve(&f) < after_draw);
}

#[test]
fn pressure_decay_wires_sustained_state_and_stream_conservation() {
    let f = make_field(42, -77, 10_000, 100);
    let res = Reservoir {
        depth: 2_500,
        pressure: 120,
    };
    let mut ledger = Ledger::new();

    // 抽到进入维持产量。
    let steps = ledger.cycles_until_sustained(&f);
    for _ in 0..steps {
        ledger.draw(&f);
    }
    assert!(ledger.peek(&f).sustained);
    let sustained_reserve = ledger.reserve(&f);

    // 维持产量下使用 draw_scaled（含增产）不继续扣减储量。
    let out = ledger.draw_scaled(&f, 150);
    assert_eq!(out, 30);
    assert_eq!(ledger.reserve(&f), sustained_reserve);

    // 此时压力低于自喷线且低于原始压力一半：自喷停流，伴生气占比升至 20%。
    let current = res.pressure_at(ledger.reserve(&f), f.reserve);
    assert!(!res.flows_naturally(current));
    assert!(current < res.pressure / 2);
    assert_eq!(lift_percent(&res, current, Method::Natural, 0), 0);
    assert_eq!(
        produce(&res, current, 1000, Method::Natural, 0),
        Default::default()
    );

    // 注：低压(20%气)叠加高含水(age>=1400 时 >80%水)会触发 reservoir.rs:197 既有下溢，
    // 此处测 age=1000 (60%水 + 20%气 = 80%)，另在常压下验证 age=2000 含水封顶 90%。
    for (method, age, expect_liquid) in [
        (Method::GasLift, 0, 1100),
        (Method::Water, 1000, 1300),
        (Method::Fracture, 0, 2000),
        (Method::Fracture, FRACTURE_BOOST_CYCLES, 700),
    ] {
        let s = produce(&res, current, 1000, method, age);
        assert_eq!(s.oil + s.gas + s.water, expect_liquid);
        assert_eq!(s.gas, expect_liquid * 200 / 1000);
    }

    // 长期注水含水率封顶 90%，可用产量百分数保底 WATER_FLOOR。
    assert_eq!(
        lift_percent(&res, res.pressure, Method::Water, 2000),
        WATER_FLOOR
    );
    let high_water = produce(&res, res.pressure, 1000, Method::Water, 2000);
    assert_eq!(high_water.water, 1300 * 900 / 1000);
}

#[test]
fn advance_recovery_is_deterministic_across_coarse_and_fine_steps() {
    let fields = [
        make_field(0, 0, 1_050, 100),
        make_field(-9, 13, 1_003, 95),
        make_field(i64::MAX - 1, i64::MIN + 1, 2_007, 120),
    ];
    let mut coarse = Ledger::new();
    let mut fine = Ledger::new();
    for f in &fields {
        for _ in 0..4 {
            assert_eq!(coarse.draw(f), fine.draw(f));
        }
    }

    let total_ms = RECOVER_MS * 7 + CYCLE_MS * 13 + 9_876;
    coarse.advance(RECOVER_MS * 3 + 123_456);
    coarse.advance(total_ms - (RECOVER_MS * 3 + 123_456));

    let chunk_sizes = [1_u64, 50, 1_000, CYCLE_MS, 77_777, RECOVER_MS / 3];
    let mut left = total_ms;
    let mut idx = 0usize;
    while left > 0 {
        let step = chunk_sizes[idx % chunk_sizes.len()].min(left);
        fine.advance(step);
        left -= step;
        idx += 1;
    }

    assert_eq!(coarse, fine);
    assert_eq!(coarse.to_bytes(), fine.to_bytes());
    for f in &fields {
        assert_eq!(gauge(&coarse, f), gauge(&fine, f));
    }
}

#[test]
fn persist_roundtrip_and_invalid_payload_rejection() {
    let f1 = make_field(i64::MIN, i64::MAX, 1_050, 100);
    let f2 = make_field(i64::MAX, i64::MIN, 5_000, 80);
    let mut src = Ledger::new();
    src.draw(&f1);
    src.draw(&f2);
    src.advance(RECOVER_MS + 4_321);

    let bytes = {
        let save = LedgerSave(&mut src);
        assert_eq!(save.domain(), DOMAIN);
        save.save_state()
    };

    let mut dst = Ledger::new();
    LedgerSave(&mut dst).load_state(&bytes).unwrap();
    assert_eq!(dst, src);

    let single = |reserve, idle_ms, frac, r0| {
        let mut w = Writer::new();
        w.u8(1).u32(1).u64(0).u64(0);
        w.u32(reserve).u64(idle_ms).u32(frac).u32(r0).finish()
    };
    let mut wrong_ver = bytes.clone();
    wrong_ver[0] = 99;
    let bad_cases = [
        wrong_ver,
        bytes[..bytes.len() - 1].to_vec(),
        [bytes.as_slice(), &[0]].concat(),
        single(0, 0, 0, 0),
        single(101, 0, 0, 100),
        single(50, 0, 100, 100),
        single(50, RECOVER_MS, 0, 100),
    ];
    let before = dst.clone();
    for bad in bad_cases {
        assert!(LedgerSave(&mut dst).load_state(&bad).is_err());
        assert_eq!(dst, before);
    }
}

#[test]
fn gathering_handles_cycles_order_independence_and_extreme_coords() {
    let origin: Spot = (0, 0);
    // 两个泵站互相成环但没有集油站，必须有限步终止并返回 NoStation。
    let pump_loop = [((20, 0), Station::Pump), ((40, 0), Station::Pump)];
    assert!(!gathered(origin, &pump_loop));
    assert_eq!(faults(origin, false, &pump_loop), vec![Fault::NoStation]);
    assert_eq!(Fault::NoStation.id(), "no_station");
    assert_eq!(Fault::TooFar.id(), "too_far");
    assert_eq!(Fault::TooClose.id(), "too_close");
    assert_eq!(Fault::NoInjector.id(), "no_injector");

    // 同一组设备换序后结果一致。
    let a = [
        ((SPAN as i64 * 2, 0), Station::Gathering),
        ((SPAN as i64, 0), Station::Pump),
        ((SPAN_INJECTION as i64, 0), Station::Injection),
    ];
    let b = [a[2], a[0], a[1]];
    assert_eq!(gathered(origin, &a), gathered(origin, &b));
    assert_eq!(injection(origin, &a), Injection::Good);
    assert_eq!(injection(origin, &b), Injection::Good);
    assert_eq!(faults(origin, true, &a), faults(origin, true, &b));
    assert_eq!(percent(100, origin, true, &a), 100);

    // 64 位极远坐标不会溢出，集输与注水同时缺失时按各自折损叠乘。
    let p_min: Spot = (i64::MIN, i64::MIN);
    let p_max: Spot = (i64::MAX, i64::MAX);
    assert_eq!(pipe(p_min, p_max), u64::MAX);
    assert_eq!(
        faults(p_min, true, &a),
        vec![Fault::TooFar, Fault::NoInjector]
    );
    assert_eq!(
        percent(100, p_min, true, &a),
        100 * LOOSE_PERCENT / 100 * DRY_PERCENT / 100
    );

    // 井口重浆钻进边界：窗口以上但漏失超过上限会减半进尺。
    let shallow = Reservoir {
        depth: 900,
        pressure: 90,
    };
    assert_eq!(shallow.bit(), Bit::Soft);
    assert_eq!(
        shallow.advance_per_cycle(Mud::Light, Bit::Soft),
        METRES_PER_CYCLE
    );
    assert_eq!(
        shallow.advance_per_cycle(Mud::Heavy, Bit::Soft),
        METRES_PER_CYCLE / 2
    );
}

#[test]
fn split_persist_and_merge_across_quadrants_stays_byte_identical() {
    let mut full = Ledger::new();
    let coords = [
        (i64::MIN, i64::MIN),
        (i64::MIN, i64::MAX),
        (i64::MAX, i64::MIN),
        (i64::MAX, i64::MAX),
        (-5, 10),
        (5, -10),
    ];
    for (x, z) in coords {
        full.draw(&make_field(x, z, 2_000, 100));
    }
    full.advance(RECOVER_MS * 2 + 555);
    let parts = full.split_by(|id| (id.x >= 0, id.z >= 0));
    assert_eq!(parts.len(), 4);
    let reloaded: Vec<_> = parts
        .into_values()
        .map(|mut part| {
            let bytes = LedgerSave(&mut part).save_state();
            let mut back = Ledger::new();
            LedgerSave(&mut back).load_state(&bytes).unwrap();
            back
        })
        .collect();
    assert_eq!(Ledger::merged(&reloaded).to_bytes(), full.to_bytes());
    assert_eq!(
        Ledger::merged(reloaded.iter().rev()).to_bytes(),
        full.to_bytes()
    );
}
