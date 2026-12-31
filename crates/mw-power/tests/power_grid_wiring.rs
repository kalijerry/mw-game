//! 电网分配、过载预警、迟滞启停、瓶颈总览与编解码的跨模块接线集成测试。

use mw_power::bottleneck::{
    BottleneckBoard, BottleneckEntry, BottleneckKind as Kind, Coord, WorldPos,
};
use mw_power::hysteresis::{
    energy_permille, HysteresisController as Ctrl, HysteresisTransition as Tr,
};
use mw_power::hysteresis_codec::{
    checksum_fnv1a64, decode_overview, encode_overview, CodecError as CErr, HysteresisRecord,
    PowerOverviewSnapshot as Snapshot, MAX_ENTRIES, SNAPSHOT_MAGIC, SNAPSHOT_VERSION,
};
use mw_power::overload::{inspect_line, inspect_transformer, LoadLevel as Lv, LoadThresholds};
use mw_power::{
    ChargeMode, GreedyAllocator, Grid, GridSpec, Link, LinkKind, LoadReq, Port, Power, Source,
    SourceKind, Store, TermStatus, Wait,
};

fn port(node: usize, tier: u8, width: u8, seq: u32) -> Port {
    Port {
        node,
        tier,
        width,
        seq,
    }
}

fn cable(a: usize, b: usize, rated_tier: u8, capacity: Power) -> Link {
    Link {
        a,
        b,
        kind: LinkKind::Cable { rated_tier },
        capacity,
    }
}

fn src(node: usize, tier: u8, width: u8, seq: u32, kind: SourceKind, max: Power) -> Source {
    Source {
        port: port(node, tier, width, seq),
        kind,
        priority: seq as u8,
        max_output: max,
    }
}

fn load_req(id: usize, node: usize, tier: u8, width: u8, demand: Power) -> LoadReq {
    LoadReq {
        id,
        port: port(node, tier, width, 100 + id as u32),
        min_tier: tier,
        demand,
    }
}

fn entry(id: u64, kind: Kind, pos: WorldPos, detail_code: u16, since_ms: u64) -> BottleneckEntry {
    BottleneckEntry {
        device_id: id,
        kind,
        pos,
        detail_code,
        since_ms,
    }
}

fn run_hysteresis_sim(
    step_cap_ms: Option<u64>,
    horizon_ms: u64,
) -> (Grid, Ctrl, BottleneckBoard, (u64, u64)) {
    let store_cap = 100 * 1000;
    let mut spec = GridSpec {
        nodes: 2,
        ..Default::default()
    };
    // 源 0 为受迟滞控制器管理的燃料机，源 1 为低出力自由源
    spec.sources.push(src(0, 1, 2, 0, SourceKind::Fuel, 60));
    spec.sources.push(src(0, 1, 1, 1, SourceKind::Free, 20));
    spec.stores.push(Store {
        port: port(0, 1, 2, 2),
        capacity: store_cap,
        leak: 0,
        charge: ChargeMode::Any,
        priority: 2,
        shared: None,
    });
    spec.links.push(cable(0, 1, 1, 100));
    let mut grid = Grid::new(spec);
    grid.add_fuel(0, 500_000);
    grid.set_free_output(1, 10);

    let mut ctrl = Ctrl::from_permille(250, 750).unwrap();
    let mut board = BottleneckBoard::new();
    let loads = [load_req(0, 1, 1, 2, 30)];

    // 初始空仓触发开启；把受控发电机设为可用
    assert_eq!(ctrl.update_level(grid.stored(0), store_cap), Tr::TurnedOn);
    let (mut on_edges, mut off_edges, mut reserve_fuel, mut t) = (1u64, 0u64, 0u64, 0u64);
    while t < horizon_ms {
        let alloc = grid.dispatch(&loads);
        assert_eq!(alloc, grid.allocate(&GreedyAllocator, &loads));
        let next_ev = grid.next_event_ms(&alloc).unwrap_or(horizon_ms - t);
        let (s, f, d) = (grid.stored(0), alloc.store_in[0], alloc.store_out[0]);
        let ev = if ctrl.is_running() && f > d {
            next_ev.min((75_000u64.saturating_sub(s)).div_ceil(f - d).max(1))
        } else if !ctrl.is_running() && d > f {
            next_ev.min((s.saturating_sub(25_000)).div_ceil(d - f).max(1))
        } else {
            next_ev
        };
        let dt = step_cap_ms.map_or(ev, |c| ev.min(c)).min(horizon_ms - t);
        assert!(dt > 0);
        grid.advance(&alloc, dt);
        t += dt;

        // 依据储能千分比驱动迟滞状态机，并同步开关燃料机
        match ctrl.update_level(grid.stored(0), store_cap) {
            Tr::TurnedOn => {
                on_edges += 1;
                if reserve_fuel > 0 {
                    grid.add_fuel(0, reserve_fuel);
                    reserve_fuel = 0;
                }
                board.clear(10, Kind::Starved);
            }
            Tr::TurnedOff => {
                off_edges += 1;
                reserve_fuel += grid.take_fuel(0);
                board.report(entry(10, Kind::Starved, [4_000_000_000, 64, -100], 1, t));
            }
            Tr::Unchanged => {}
        }
    }
    (grid, ctrl, board, (on_edges, off_edges))
}

#[test]
fn grid_alloc_overload_and_bottleneck_wiring() {
    let mut spec = GridSpec {
        nodes: 3,
        ..Default::default()
    };
    spec.sources.push(src(0, 2, 2, 0, SourceKind::Free, 120));
    spec.links.push(Link {
        a: 0,
        b: 1,
        kind: LinkKind::Transformer { high_tier: 2 },
        capacity: 100,
    });
    spec.links.push(cable(1, 2, 1, 90));

    let loads = [
        load_req(0, 2, 1, 2, 40),
        load_req(1, 2, 1, 2, 40),
        load_req(2, 2, 1, 2, 20),
    ];
    let mut grid = Grid::new(spec.clone());
    grid.set_free_output(0, 120);

    let alloc = grid.dispatch(&loads);
    assert_eq!(alloc, grid.allocate(&GreedyAllocator, &loads));
    assert_eq!((alloc.loads[0].granted, alloc.loads[1].granted), (40, 40));
    assert_eq!(
        (alloc.loads[2].granted, alloc.loads[2].wait),
        (0, Wait::Link(1))
    );

    let th = LoadThresholds::default();
    let xf_status = inspect_transformer(2, alloc.link_used[0], spec.links[0].capacity, th);
    assert_eq!((xf_status.level, xf_status.load_permille), (Lv::Warn, 800));
    assert!(xf_status.needs_alert());
    let cable_status = inspect_line(1, 1, alloc.link_used[1], spec.links[1].capacity, th);
    assert_eq!((cable_status.level, cable_status.headroom), (Lv::Warn, 10));

    let far_x: Coord = 10_000_000_000;
    let mut board = BottleneckBoard::new();
    board.report(entry(
        200,
        Kind::Undervoltage,
        [far_x, 64, -far_x],
        xf_status.level as u16,
        100,
    ));
    assert_eq!(board.counts().undervoltage, 1);

    // 扩容下游电缆后重算，全负载满足且预警解除
    spec.links[1].capacity = 120;
    grid.set_network(3, spec.links.clone());
    let upgraded = grid.dispatch(&loads);
    assert!(upgraded.loads.iter().all(|l| l.wait == Wait::None));
    assert_eq!(
        inspect_line(1, 1, upgraded.link_used[1], spec.links[1].capacity, th).level,
        Lv::Warn
    );
    let roomy_status = inspect_line(1, 1, upgraded.link_used[1], 200, th);
    assert!(!roomy_status.needs_alert());
    assert!(board.clear(200, Kind::Undervoltage));
    assert_eq!(board.counts().total(), 0);
}

#[test]
fn coarse_and_fine_step_determinism_with_hysteresis_and_codec() {
    let horizon_ms = 6_000;
    let (cg, cc, cb, ce) = run_hysteresis_sim(None, horizon_ms);
    let (fg, fc, fb, fe) = run_hysteresis_sim(Some(5), horizon_ms);

    assert_eq!(
        (cg.fuel(0), cg.stored(0), cc),
        (fg.fuel(0), fg.stored(0), fc)
    );
    assert_eq!((&cb, ce), (&fb, fe));
    assert!(ce.0 >= 1 && ce.1 >= 1);

    let snap = |controller, bottlenecks| Snapshot {
        controllers: vec![HysteresisRecord {
            device_id: 10,
            controller,
        }],
        bottlenecks,
    };
    let snap_coarse = snap(cc, cb);
    let snap_fine = snap(fc, fb);
    let bytes_coarse = encode_overview(&snap_coarse).unwrap();
    assert_eq!(bytes_coarse, encode_overview(&snap_fine).unwrap());

    let decoded = decode_overview(&bytes_coarse).unwrap();
    assert_eq!(decoded, snap_coarse);
    // 校验解码后在死区内仍维持锁存状态，不因读档抖动
    let mut restored = decoded.controllers[0].controller;
    assert_eq!(restored.update(500), Tr::Unchanged);
    assert_eq!(restored.is_running(), cc.is_running());
}

#[test]
fn codec_rejects_oversized_header_and_preserves_64bit_order() {
    // 伪造头部声明 MAX_ENTRIES + 1 并重算合法校验尾，确认直接拒收而不分配大缓冲区
    let mut forged = Vec::with_capacity(21);
    forged.extend_from_slice(&SNAPSHOT_MAGIC);
    forged.push(SNAPSHOT_VERSION);
    forged.extend_from_slice(&((MAX_ENTRIES + 1) as u32).to_le_bytes());
    forged.extend_from_slice(&0u32.to_le_bytes());
    let sum = checksum_fnv1a64(&forged);
    forged.extend_from_slice(&sum.to_le_bytes());
    assert_eq!(
        decode_overview(&forged),
        Err(CErr::TooManyEntries(MAX_ENTRIES + 1))
    );

    // 仅高 32 位不同的远坐标在排序与编解码往返后须保持全 64 位顺序
    let hi_step: Coord = 1_i64 << 33;
    let board = BottleneckBoard::from_entries([
        entry(2, Kind::Undervoltage, [2 * hi_step + 7, 64, 0], 1, 500),
        entry(1, Kind::Undervoltage, [hi_step + 7, 64, 0], 1, 500),
        entry(3, Kind::Undervoltage, [-(2 * hi_step + 7), 64, 0], 1, 500),
    ]);
    let snap = Snapshot {
        controllers: vec![],
        bottlenecks: board.clone(),
    };
    let decoded = decode_overview(&encode_overview(&snap).unwrap()).unwrap();
    assert_eq!(decoded.bottlenecks, board);
    let ids: Vec<u64> = decoded
        .bottlenecks
        .entries()
        .iter()
        .map(|e| e.device_id)
        .collect();
    assert_eq!(ids, vec![3, 1, 2]);
}

#[test]
fn overvoltage_isolation_and_deadband_chatter_guard() {
    let mut spec = GridSpec {
        nodes: 2,
        ..Default::default()
    };
    spec.sources.push(src(0, 2, 1, 0, SourceKind::Free, 90));
    spec.links.push(cable(0, 1, 1, 90));
    let mut grid = Grid::new(spec);
    grid.set_free_output(0, 90);

    let alloc = grid.dispatch(&[load_req(0, 1, 1, 2, 40)]);
    assert_eq!(alloc.loads[0].wait, Wait::Status(TermStatus::Overvoltage));

    let th = LoadThresholds::default();
    let line = inspect_line(2, 1, alloc.link_used[0], 90, th);
    assert_eq!(line.level, Lv::Overvoltage);
    assert!(line.needs_alert());

    // 迟滞控制器在高阈值附近微幅震荡时不得产生多余启停边沿
    let cap = 200_000;
    let mut ctrl = Ctrl::from_permille(300, 700).unwrap();
    assert_eq!(ctrl.update_level(50_000, cap), Tr::TurnedOn);
    assert_eq!(energy_permille(50_000, cap), 250);
    for stored in [62_000, 100_000, 138_000, 80_000] {
        assert_eq!(ctrl.update_level(stored, cap), Tr::Unchanged);
        assert!(ctrl.is_running());
    }
    assert_eq!(ctrl.update_level(140_000, cap), Tr::TurnedOff);
    assert_eq!(ctrl.update_level(138_000, cap), Tr::Unchanged);
    assert!(!ctrl.is_running());
}
