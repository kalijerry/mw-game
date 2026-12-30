//! 多电源多负载调度、共享储能充放守恒、步频无关确定性与边界/欠压/过载校验集成测试。
#[allow(dead_code)]
mod common;
use common::*;
use mw_power::*;
use mw_power_opt::*;

fn fuel_src(node: usize, seq: u32, priority: u8, max_output: Power) -> Source {
    Source {
        port: port(node, seq),
        priority,
        kind: SourceKind::Fuel,
        max_output,
    }
}

fn bounded_store(node: usize, seq: u32, width: u8, charge: ChargeMode, capacity: Energy) -> Store {
    Store {
        port: Port {
            node,
            seq,
            tier: 1,
            width,
        },
        priority: 2,
        charge,
        capacity,
        leak: 0,
        shared: None,
    }
}

fn total(v: &[u64]) -> u64 {
    v.iter().sum()
}

fn assert_conserved(alloc: &Allocation) {
    let supply = total(&alloc.source_out) + total(&alloc.store_out);
    let demand = total(&grants(alloc)) + total(&alloc.store_in);
    assert_eq!(supply, demand, "供电与负荷及储能充电总量必须守恒");
}

#[test]
fn multi_source_multi_load_shared_store_charge_and_discharge_conserve_power() {
    let mut g = Grid::new(GridSpec {
        nodes: 4,
        sources: vec![free(0, 1, 90), fuel_src(3, 1, 3, 60)],
        links: vec![cable(0, 1, 100), cable(1, 2, 100), cable(2, 3, 100)],
        stores: vec![bounded_store(1, 20, 1, ChargeMode::Any, 500)],
    });
    g.add_store_port(0, port(2, 21));
    g.add_fuel(1, 500);
    g.set_free_output(0, 80);
    g.set_stored(0, 100);

    let opts = Options {
        classes: Some(LoadClass(vec![0, 1, 1])),
        sharing: SupplySharing::Level,
        ..Options::default()
    };

    // 阶段 A：免费电源富余，先满足全部负载，再经共享储能单台限额（width=1 => 30）充电。
    let loads_a = [load(0, 1, 20), load(1, 2, 15), load(2, 2, 15)];
    let d_a = check(&g.allocation_input(&loads_a), opts.clone());
    assert_eq!(grants(&d_a.allocation), [20, 15, 15]);
    assert_eq!(total(&d_a.allocation.store_out), 0);
    assert_eq!(total(&d_a.allocation.store_in), 30);
    assert_eq!(d_a.allocation.source_out, [80, 0]);
    assert_conserved(&d_a.allocation);

    // 阶段 B：免费电源不足，由共享储能放电（限额 30）与恰好等于缺口的燃料（30）协同补足。
    g.set_free_output(0, 20);
    let loads_b = [load(0, 1, 30), load(1, 2, 30), load(2, 2, 20)];
    let mut i_b = g.allocation_input(&loads_b);
    i_b.source_avail[1] = 30;
    let d_b = check(&i_b, opts.clone());
    assert_eq!(grants(&d_b.allocation), [30, 30, 20]);
    assert_eq!(total(&d_b.allocation.store_in), 0);
    assert_eq!(total(&d_b.allocation.store_out), 30);
    assert_eq!(d_b.allocation.source_out, [20, 30]);
    assert_conserved(&d_b.allocation);

    // 阶段 C：燃料耗尽形成过载，保留高优先组并按同级最大准入挑选负载，拒绝项携带等待原因。
    g.set_free_output(0, 20);
    let loads_c = [load(0, 1, 15), load(1, 2, 30), load(2, 2, 20)];
    let mut i_c = g.allocation_input(&loads_c);
    i_c.source_avail[1] = 0;
    let d_c = check(&i_c, opts);
    assert_eq!(grants(&d_c.allocation), [15, 30, 0]);
    assert_eq!(d_c.allocation.loads[2].wait, Wait::SourceShort);
    assert_conserved(&d_c.allocation);
}

#[test]
fn shared_store_with_free_only_mode_blocks_fuel_charging_across_ports() {
    let mut g = Grid::new(GridSpec {
        nodes: 3,
        sources: vec![fuel_src(0, 0, 1, 80), free(2, 2, 40)],
        links: vec![cable(0, 1, 100), cable(1, 2, 100)],
        stores: vec![bounded_store(1, 20, 1, ChargeMode::FreeOnly, 100)],
    });
    g.add_store_port(0, port(2, 21));
    g.add_fuel(0, 500);
    g.set_free_output(1, 0);
    g.set_stored(0, 99);

    let loads = [load(0, 1, 20)];
    let fuel_only = check(&g.allocation_input(&loads), Options::default());
    assert_eq!(total(&fuel_only.allocation.store_in), 0);
    assert_eq!(fuel_only.allocation.source_out, [20, 0]);
    assert_conserved(&fuel_only.allocation);

    // 免费电源接入后，剩余容量仅 1，双端口合计只能充入 1。
    g.set_free_output(1, 40);
    let with_free = check(&g.allocation_input(&loads), Options::default());
    assert_eq!(total(&with_free.allocation.store_in), 1);
    assert_conserved(&with_free.allocation);
}

#[test]
fn cadence_independent_settlement_with_multi_source_and_shared_store() {
    let settle = |step_ms: u64| {
        let mut g = Grid::new(GridSpec {
            nodes: 3,
            sources: vec![free(0, 1, 20), fuel_src(2, 1, 2, 40)],
            links: vec![cable(0, 1, 80), cable(1, 2, 80)],
            stores: vec![bounded_store(1, 20, 1, ChargeMode::Any, 120_000)],
        });
        g.add_store_port(0, port(2, 21));
        g.set_free_output(0, 20);
        g.add_fuel(1, 150_000);
        g.set_stored(0, 40_000);

        let loads = [load(0, 1, 25), load(1, 2, 15)];
        let mut opts = Options {
            classes: Some(LoadClass(vec![0, 1])),
            sharing: SupplySharing::Level,
            ..Options::default()
        };
        let mut remain = 20_000;
        let mut last = None;
        while remain != 0 {
            let opt = OptAllocator::new(opts.clone());
            let a = g.allocate(&opt, &loads);
            opts.hint = Hint {
                granted: a
                    .loads
                    .iter()
                    .filter(|r| r.granted > 0)
                    .map(|r| r.id)
                    .collect(),
                source_out: a.source_out.clone(),
            };
            let dt = step_ms
                .min(remain)
                .min(g.next_event_ms(&a).unwrap_or(u64::MAX));
            g.advance(&a, dt);
            remain -= dt;
            last = Some(a);
        }
        (g.fuel(1), g.stored(0), last.unwrap())
    };

    let expected = settle(20_000);
    assert_eq!(settle(2_500), expected);
    assert_eq!(settle(370), expected);
    assert_eq!(settle(1), expected);
}

#[test]
fn boundary_capacities_zero_exact_and_full_store_invariants() {
    let mut g = Grid::new(GridSpec {
        nodes: 3,
        sources: vec![free(0, 1, 60)],
        links: vec![cable(0, 1, 60), cable(1, 2, 30)],
        stores: vec![bounded_store(1, 20, 1, ChargeMode::Any, 100)],
    });
    g.add_store_port(0, port(2, 21));
    g.set_free_output(0, 60);

    // 储能为空：放电必须为 0，充电恰好吃满单台端口限额（30）。
    g.set_stored(0, 0);
    let loads = [load(0, 1, 30), load(1, 1, 0)];
    let empty = check(&g.allocation_input(&loads), Options::default());
    assert_eq!(total(&empty.allocation.store_out), 0);
    assert_eq!(total(&empty.allocation.store_in), 30);
    assert_eq!(empty.allocation.loads[0].wait, Wait::None);
    assert_eq!(empty.allocation.loads[1].wait, Wait::None);
    assert_eq!(empty.allocation.link_used[0], 60);

    // 储能已满：充电必须为 0，且满载线路下恰好满足 60。
    g.set_stored(0, 100);
    g.set_free_output(0, 30);
    let full_loads = [load(0, 1, 30), load(1, 2, 30)];
    let full = check(&g.allocation_input(&full_loads), Options::default());
    assert_eq!(total(&full.allocation.store_in), 0);
    assert_eq!(total(&full.allocation.store_out), 30);
    assert_eq!(grants(&full.allocation), [30, 30]);
    assert_eq!(full.allocation.link_used, [30, 30]);
    assert_conserved(&full.allocation);
}

#[test]
fn tier_undervoltage_and_overload_status_reported_consistently() {
    let g = Grid::new(GridSpec {
        nodes: 4,
        sources: vec![free(0, 1, 60)],
        links: vec![cable(0, 1, 30), cable(1, 2, 60)],
        stores: vec![],
    });
    let mut low_tier = load(10, 1, 10);
    low_tier.min_tier = 2;
    let mut port_a = load(11, 2, 30);
    port_a.port.width = 1;
    let mut port_b = load(12, 2, 1);
    port_b.port = port_a.port;
    let link_blocked = load(13, 2, 10);
    let isolated = load(14, 3, 1);
    let loads = [low_tier, port_a, port_b, link_blocked, isolated];
    let opts = Options {
        classes: Some(LoadClass(vec![0, 0, 1, 1, 1])),
        sharing: SupplySharing::Level,
        ..Options::default()
    };
    let d = check(&input(&g, &loads), opts);
    assert_eq!(grants(&d.allocation), [0, 30, 0, 0, 0]);
    assert_eq!(
        d.allocation.loads[0].wait,
        Wait::Status(TermStatus::TierTooLow)
    );
    assert_eq!(d.allocation.loads[2].wait, Wait::PortLimit);
    assert_eq!(d.allocation.loads[3].wait, Wait::Link(0));
    assert_eq!(
        d.allocation.loads[4].wait,
        Wait::Status(TermStatus::NoSupply)
    );
}

#[test]
fn checker_catches_shared_store_source_port_and_link_boundary_violations() {
    let mut g = Grid::new(GridSpec {
        nodes: 3,
        sources: vec![free(0, 1, 60)],
        links: vec![cable(0, 1, 60), cable(1, 2, 60)],
        stores: vec![bounded_store(1, 20, 1, ChargeMode::Any, 100)],
    });
    g.add_store_port(0, port(2, 21));
    g.set_free_output(0, 20);
    g.set_stored(0, 80);

    let mut l0 = load(0, 1, 20);
    l0.port.width = 1;
    let mut l1 = load(1, 2, 30);
    l1.port.width = 1;
    let loads = [l0, l1];
    let i = g.allocation_input(&loads);
    let base = check(&i, Options::default());

    let chk = |d: &Detailed| check_allocation(&i, d);

    // 共享储能双端口各未超限，但整台放电合计超过主端口限额 30。
    let mut store_bad = base.clone();
    store_bad.allocation.store_out = vec![20, 15];
    store_bad.allocation.source_out[0] = 15;
    assert_eq!(chk(&store_bad), Err(Violation::StoreOverCap(0)));

    // 供电端出力超过可用上限。
    let mut src_bad = base.clone();
    src_bad.allocation.source_out[0] = 21;
    assert_eq!(chk(&src_bad), Err(Violation::SourceOverCap(0)));

    // 链路绝对流量与有向流量不一致。
    let mut link_bad = base.clone();
    link_bad.allocation.link_used[0] = 99;
    assert_eq!(chk(&link_bad), Err(Violation::LinkOverCapacity(0)));

    // 部分准入（0 < granted < demand）。
    let mut partial_bad = base.clone();
    partial_bad.allocation.loads[1].granted = 15;
    assert_eq!(chk(&partial_bad), Err(Violation::PartialBatch(1)));

    // 同节点同端口序号容量越界。
    let shared_loads = [l0, LoadReq { id: 1, ..l0 }];
    let shared_i = g.allocation_input(&shared_loads);
    let mut port_bad = check(&shared_i, Options::default());
    port_bad.allocation.loads[1].granted = 20;
    port_bad.allocation.loads[1].wait = Wait::None;
    let bad_port = Violation::PortShared { node: 1, seq: 0 };
    assert_eq!(check_allocation(&shared_i, &port_bad), Err(bad_port));

    // 节点净功率不守恒。
    let mut balance_bad = base;
    balance_bad.allocation.source_out[0] = 19;
    assert_eq!(chk(&balance_bad), Err(Violation::NodeNotBalanced(0)));
}
