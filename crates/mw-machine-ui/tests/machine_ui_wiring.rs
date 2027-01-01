//! `mw-machine-ui` 跨模块接线集成测试。

use mw_items::{Inventory as SlotInv, ItemStack};
use mw_machine::{FaceMode, Inventory as Stock, Machine};
use mw_machine_ui::byproduct_atlas::{
    typical_byproduct_atlas, ByproductAtlas, ByproductEdge, LoopStatus, ResourceKind, ResourceRef,
};
use mw_machine_ui::multiblock_codec::{
    decode_plan, encode_plan, fnv1a_32, ByproductLoopSnapshot, CodecError, DirectRoute,
    MultiblockPlanPayload, ParallelConfig, MAX_KEY_BYTES,
};
use mw_machine_ui::multiblock_expand::{advise_expansion, ExpansionBottleneck};
use mw_machine_ui::overclock_hint::{
    compute_overclock_hint, compute_proportional_hint, OverclockMode, ThermalBudget,
};
use mw_machine_ui::{
    face_io, fill, hide_power, sized_layout, totals, MachineAdapter, IN_SLOTS, OUT_SLOTS,
};
use mw_power::Port;
use mw_sandbox::builtin;
use mw_ui::machine::{FaceIo, GaugeKind, MachineModel, Tone};
use mw_ui::machine_valve::ValveSetting;

fn new_machine(in_cap: u32, out_cap: u32) -> Machine {
    let p = Port {
        node: 0,
        tier: 1,
        width: 4,
        seq: 1,
    };
    Machine::new(2, 2, p, Stock::new(in_cap), Stock::new(out_cap))
}

fn resign(bytes: &mut [u8]) {
    let split = bytes.len() - 4;
    let sum = fnv1a_32(&bytes[..split]);
    bytes[split..].copy_from_slice(&sum.to_le_bytes());
}

fn parallel_cfg(
    base: u32,
    inp: u32,
    energy: u32,
    power: u64,
    wall: u32,
    shell: u32,
) -> ParallelConfig {
    ParallelConfig {
        base_parallel: base,
        input_hatches: inp,
        energy_hatches: energy,
        hatches_per_parallel: 1,
        power_per_parallel: power,
        energy_hatch_capacity: power * 2,
        shared_wall_cells: wall,
        unit_shell_cells: shell,
        target_parallel: 4,
        pipe_direct: true,
    }
}

fn minimal_payload() -> MultiblockPlanPayload {
    MultiblockPlanPayload {
        parallel: parallel_cfg(2, 2, 1, 100, 6, 20),
        routes: vec![DirectRoute {
            route_id: 1,
            source_key: "acid_mist".into(),
            target_key: "dilute_acid".into(),
            kind: ResourceKind::Fluid,
            fluid_direct: true,
            max_rate_ml_per_s: 800,
        }],
        byproducts: vec![ByproductLoopSnapshot {
            origin: ResourceRef::item("mineral_slag"),
            status: LoopStatus::Refined,
            blocks_line: false,
            pipe_direct_all: true,
            cycle_node_count: 0,
            reachable_recipes: vec![1],
        }],
    }
}

#[test]
fn face_io_maps_all_six_faces_in_order() {
    use {FaceIo as I, FaceMode as M};
    let pairs = [
        (M::Both, I::Both),
        (M::In, I::In),
        (M::Out, I::Out),
        (M::Closed, I::Closed),
        (M::In, I::In),
        (M::Both, I::Both),
    ];
    let (reg, _) = builtin().unwrap();
    let mut m = new_machine(100, 100);
    for (face, (mode, _)) in pairs.iter().copied().enumerate() {
        m.set_face_mode(face, mode);
    }
    let expected = pairs.map(|(_, io)| io);
    assert_eq!(face_io(m.faces()), expected);
    assert_eq!(
        MachineAdapter::new(&mut m, &reg, "反应釜").face_io(),
        Some(expected)
    );
}

#[test]
fn adapter_projects_valve_status_hall_and_fluid_gauges() {
    let (reg, _) = builtin().unwrap();
    // 输入与输出各挂 3 槽，验证每侧最多投影 2 个液柱槽位。
    let mut m = new_machine(500, 500).with_tanks(&[2_000, 1_500, 1_000], &[3_000, 2_500, 500]);
    m.tanks_in[0].write().unwrap().restore(Some((1, 750)));
    m.tanks_out[1].write().unwrap().restore(Some((3, 1_250)));
    let valve = ValveSetting {
        now: 600,
        default: 600,
        max: 900,
    };
    let mut a = MachineAdapter::new(&mut m, &reg, "汽轮反应组")
        .with_valve(Some(valve))
        .with_hall(true);
    assert_eq!((a.valve(), a.valve_set()), (Some(valve), None));
    a.set_valve(900);
    assert_eq!(
        (a.valve_set(), a.valve().map(|v| v.now)),
        (Some(900), Some(900))
    );
    assert!(a.can_cover_hall() && a.active_batches() == 0 && a.tone() == Tone::Waiting);
    assert!(a.status().is_some() && a.readout().is_some());
    assert_eq!(a.spec().gauges.len(), 6);
    assert_eq!((a.gauge(2), a.gauge(3)), ((750, 2_000), (0, 1_500)));
    assert_eq!(
        (a.gauge(4), a.gauge(5), a.gauge(6)),
        ((0, 3_000), (1_250, 2_500), (0, 1))
    );
    drop(a);
    let custom = MachineAdapter::new(&mut m, &reg, "汽轮反应组")
        .with_status(Some("自定义提示：缺稀酸 250".into()));
    assert_eq!(custom.status().as_deref(), Some("自定义提示：缺稀酸 250"));
}

#[test]
fn fill_skips_unknown_items_and_layout_helpers_preserve_gauge_order() {
    let (reg, _) = builtin().unwrap();
    let coal = reg.id("coal").unwrap();
    let mut slots = SlotInv::new(IN_SLOTS + OUT_SLOTS);
    let items = vec![(u32::MAX, 12), (coal.0, 5)];
    let shown = fill(&reg, &mut slots, 0..IN_SLOTS, items);
    assert_eq!((shown.get(&u32::MAX), shown.get(&coal.0)), (None, Some(&5)));
    assert_eq!(slots.get(0), Some(ItemStack::new(coal, 5)));
    assert_eq!(totals(&slots, 0..IN_SLOTS).get(&coal.0), Some(&5));

    let mut spec = sized_layout("冶炼箱", 2, 2, &[]);
    let kinds =
        |s: &mw_ui::machine::MachineSpec| s.gauges.iter().map(|g| g.kind).collect::<Vec<_>>();
    let before = kinds(&spec);
    hide_power(&mut spec);
    assert_eq!(before, kinds(&spec));
    let p = spec
        .gauges
        .iter()
        .find(|g| g.kind == GaugeKind::Energy)
        .unwrap();
    assert!(p.rect.w == 0.0 && p.rect.h == 0.0 && p.label.is_empty());

    let s = sized_layout("大储仓", 0, 12, &[]);
    assert_eq!(s.slots.len(), 12);
    assert!(s.gauges.iter().all(|g| g.rect.w == 0.0 && g.rect.h == 0.0));
}

#[test]
fn byproduct_atlas_ordering_is_deterministic_across_insert_orders() {
    let mk = |id, inp, out, bp| ByproductEdge {
        recipe_id: id,
        label: format!("step_{id}"),
        inputs: vec![inp],
        outputs: vec![out],
        byproducts: vec![bp],
        fluid_direct: true,
    };
    let (va, lb) = (
        ResourceRef::fluid("vapor_a"),
        ResourceRef::fluid("liquid_b"),
    );
    let (sx, ae) = (ResourceRef::item("slag_x"), ResourceRef::item("ash_end"));
    let edges = vec![
        mk(10, va.clone(), lb.clone(), sx.clone()),
        mk(20, lb, ResourceRef::item("ore_clean"), va.clone()),
        mk(30, sx.clone(), ResourceRef::item("metal_dust"), ae.clone()),
    ];
    let fwd = ByproductAtlas::from_recipes(edges.clone());
    let rev = ByproductAtlas::from_recipes(edges.into_iter().rev());
    assert_eq!(fwd.blocking_byproducts(), rev.blocking_byproducts());
    assert_eq!(fwd.cycle_nodes(), rev.cycle_nodes());
    for target in [&va, &sx, &ae] {
        assert_eq!(fwd.lookup(target), rev.lookup(target));
    }
    assert_eq!(fwd.lookup(&ae).status, LoopStatus::DeadEnd);
}

#[test]
fn codec_rejects_invalid_configs_enums_and_utf8() {
    use CodecError::*;
    let check = |f: fn(&mut MultiblockPlanPayload), err: CodecError| {
        let mut p = minimal_payload();
        f(&mut p);
        assert_eq!(encode_plan(&p), Err(err));
    };
    check(
        |p| p.parallel.base_parallel = 0,
        InvalidField("base_parallel"),
    );
    check(
        |p| p.parallel.hatches_per_parallel = 0,
        InvalidField("hatches_per_parallel"),
    );
    check(
        |p| p.parallel.target_parallel = 0,
        InvalidField("target_parallel"),
    );
    check(
        |p| p.parallel.energy_hatch_capacity = 0,
        InvalidField("energy_hatch_capacity"),
    );
    check(
        |p| p.byproducts[0].cycle_node_count = 2,
        InvalidField("cycle_node_count"),
    );
    check(
        |p| p.routes[0].source_key.clear(),
        InvalidField("source_key"),
    );
    check(
        |p| p.routes[0].target_key = "k".repeat(MAX_KEY_BYTES + 1),
        StringTooLong("target_key", MAX_KEY_BYTES + 1),
    );

    let payload = minimal_payload();
    let mut bad_enum = encode_plan(&payload).unwrap();
    let header = 4 + 1 + 45 + 2 + 4;
    let r0 = &payload.routes[0];
    let kind_pos = header + (1 + r0.source_key.len()) + (1 + r0.target_key.len());
    bad_enum[kind_pos] = 99;
    resign(&mut bad_enum);
    assert_eq!(decode_plan(&bad_enum), Err(InvalidEnum("ResourceKind", 99)));

    let mut bad_utf8 = encode_plan(&payload).unwrap();
    bad_utf8[header + 1] = 0xFF;
    resign(&mut bad_utf8);
    assert_eq!(decode_plan(&bad_utf8), Err(InvalidUtf8("source_key")));
}

#[test]
fn overclock_thermal_boundary_and_end_to_end_plan_wiring() {
    let exact = ThermalBudget {
        heat_capacity: 80,
        heat_per_step: 45,
        ambient_margin: 10,
    };
    let ok = compute_overclock_hint(3, 1, 2_000, 100, Some(exact));
    assert_eq!(
        (ok.mode, ok.thermal_margin, ok.thermal_ok),
        (OverclockMode::Lossy, Some(0), true)
    );
    assert!(ok.summary().contains("热容余量 +0"));

    let tight = ThermalBudget {
        heat_capacity: 79,
        ..exact
    };
    let over = compute_proportional_hint(3, 1, 2_000, 100, Some(tight));
    assert_eq!(
        (over.mode, over.thermal_margin, over.thermal_ok),
        (OverclockMode::Proportional, Some(-1), false)
    );
    assert!(over.summary().contains("热容超载 -1"));

    let atlas = typical_byproduct_atlas();
    let payload = MultiblockPlanPayload {
        parallel: parallel_cfg(4, 4, 1, 150, 8, 24),
        routes: vec![],
        byproducts: vec![ByproductLoopSnapshot::from_path(
            &atlas.lookup(&ResourceRef::fluid("acid_mist")),
        )],
    };
    let decoded = decode_plan(&encode_plan(&payload).unwrap()).unwrap();
    let advice = advise_expansion(&decoded.parallel.to_expansion_spec("直连化工反应塔"));
    assert_eq!(advice.bottleneck, ExpansionBottleneck::EnergyHatch);
    assert_eq!(
        (advice.add_energy_hatches, advice.saved_shell_cells),
        (1, 16)
    );
    assert!(advice.pipe_direct);
}
