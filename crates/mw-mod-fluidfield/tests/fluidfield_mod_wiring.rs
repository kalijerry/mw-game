//! 流体场模组层井口/泵升/分片刷新联动、编解码拒收、步长确定性与 64 位远坐标隔离测试。

use mw_fluidfield::reservoir::{Method, Reservoir};
use mw_fluidfield::{Field, FieldMap, Ledger, CYCLE_MS, RECOVER_MS};
use mw_machine::SourceGate;
use mw_mod_fluidfield::{
    derived_fluids, field_region, merge_ledgers, partition_ledger, Fault, FieldId, FieldSnapshot,
    FluidFieldModule, FluidFieldSystem, Station, Wells, FLUIDFIELD_ID, MANIFEST,
};
use mw_runtime::profile::WorldProfile;
use mw_runtime::{step_shards, ModuleSet, Par, RawCmd, System, WorldConfig, Writer};
use mw_world::{BlockPos, Coord};
use mw_worldgen::LatticeFields;
use std::collections::BTreeMap;

const SEED: i64 = 9;
const WELL: &str = "well_fluid";
const FLOODED: &str = "flooded_fluid";

fn fluid_names() -> (BTreeMap<u32, String>, BTreeMap<String, u32>) {
    let mut by_id = BTreeMap::new();
    let mut by_name = BTreeMap::new();
    let base = ["water", "crude_oil", "light_gas"];
    for (idx, name) in base.into_iter().chain(derived_fluids()).enumerate() {
        let id = idx as u32 + 1;
        by_id.insert(id, name.to_string());
        by_name.insert(name.to_string(), id);
    }
    (by_id, by_name)
}

fn tool_id(by_name: &BTreeMap<String, u32>, res: &Reservoir) -> u32 {
    let key = format!("bore_{:?}_{:?}", res.bit(), res.advised_mud()).to_lowercase();
    by_name[&key]
}

fn find_flowing_crude() -> BlockPos {
    let map = LatticeFields::new(SEED);
    let (names, by_name) = fluid_names();
    (-20_000 as Coord..20_000)
        .step_by(48)
        .map(|x| BlockPos::new(x, 40, 0))
        .find(|&pos| {
            let Some(f) = map
                .field_at(pos.x, pos.z)
                .filter(|f| f.fluid == "crude_oil")
            else {
                return false;
            };
            let res = Reservoir::of(&f);
            let mut probe = Wells::new(SEED, names.clone());
            while probe.draw(pos, tool_id(&by_name, &res), 2_000) > 0 {}
            probe.draw(pos, by_name[WELL], u32::MAX) > 0
        })
        .expect("种子中应存在可自喷原油井")
}

fn drill_well(wells: &mut Wells, by_name: &BTreeMap<String, u32>, pos: BlockPos) {
    let field = LatticeFields::new(SEED).field_at(pos.x, pos.z).unwrap();
    let res = Reservoir::of(&field);
    while wells.draw(pos, tool_id(by_name, &res), 2_000) > 0 {}
    assert_eq!(wells.drilled(pos), res.depth);
}

fn raw_cmd(op: u64, rev: u64, payload: &str) -> RawCmd {
    let payload = payload.into();
    RawCmd {
        target: FLUIDFIELD_ID.into(),
        player: 1,
        op,
        expected_revision: rev,
        payload,
    }
}

fn cfg(threads: usize) -> WorldConfig {
    WorldConfig {
        seed: SEED as u64,
        tick_ms: 50,
        threads,
    }
}

#[test]
fn manifest_registry_and_well_site_gathering_wiring() {
    assert_eq!(
        (MANIFEST.id, MANIFEST.namespaces, MANIFEST.domains),
        ("fluidfield", &["fluidfield"][..], &[FLUIDFIELD_ID][..])
    );
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());
    assert_eq!(derived_fluids().count(), 10);

    let mut set = ModuleSet::new();
    set.add(FluidFieldModule::for_profile(&WorldProfile::stable()));
    let w = set.build(cfg(1)).unwrap();
    for id in ["base:water", "base:crude_oil", "base:light_gas"] {
        assert!(w.handle("fluid", id).is_some(), "未注册 fluid:{id}");
    }
    for id in ["base:pump_rig_t1", "base:pump_rig_t2", "base:pump_rig_t3"] {
        assert!(w.handle("block", id).is_some(), "未注册 block:{id}");
    }
    assert!(w.handle("item", "base:field_gauge").is_some());

    let (names, by_name) = fluid_names();
    let pos = find_flowing_crude();
    let mut staged = Wells::new(SEED, names.clone());
    staged.at(0);
    staged.at(CYCLE_MS);
    staged.at(CYCLE_MS - 1);
    assert_eq!(staged.snapshot().now_ms, CYCLE_MS);

    let gather = BlockPos::new(pos.x + 24, pos.y, pos.z);
    let pump = BlockPos::new(pos.x + 56, pos.y, pos.z);
    let inj = BlockPos::new(pos.x, pos.y, pos.z + 24);
    staged.set_station(gather, Some(Station::Gathering));
    staged.set_station(pump, Some(Station::Pump));
    staged.set_station(inj, Some(Station::Injection));
    let raw = staged.save();
    let mut loaded = Wells::new(SEED, names.clone());
    loaded.load(&raw).unwrap();
    assert_eq!(loaded.snapshot().now_ms, CYCLE_MS);
    assert_eq!(loaded.layout(), staged.layout());
    assert_eq!(loaded.snapshot(), staged.snapshot());

    // 钻井、注水增产与集输故障联动，并验证自由集输开关。
    let mut wells = Wells::new(SEED, names);
    drill_well(&mut wells, &by_name, pos);
    assert!(wells.faults(pos).contains(&Fault::NoStation));
    wells.set_station(gather, Some(Station::Gathering));
    assert!(wells.faults(pos).is_empty());
    assert!(wells.draw(pos, by_name[FLOODED], u32::MAX) > 0);
    assert_eq!(wells.lifted_cycles(pos, Method::Water), 1);
    assert!(wells.faults(pos).contains(&Fault::NoInjector));
    let near = BlockPos::new(pos.x + 4, pos.y, pos.z);
    wells.set_station(near, Some(Station::Injection));
    assert!(wells.faults(pos).contains(&Fault::TooClose));
    wells.set_free_gathering(true);
    assert!(wells.faults(pos).is_empty());
    wells.set_free_gathering(false);
    wells.set_station(near, None);
    wells.set_station(inj, Some(Station::Injection));
    assert!(wells.faults(pos).is_empty());
}

#[test]
fn sharded_refresh_and_direct_ledger_merge_wiring() {
    let module = FluidFieldModule::for_profile(&WorldProfile::test());
    assert!(module.is_sharded());
    let mut set = ModuleSet::new();
    set.add(module);
    let mut world = set.build(cfg(2)).unwrap();

    let pos = find_flowing_crude();
    let field = LatticeFields::new(SEED).field_at(pos.x, pos.z).unwrap();
    let draw_cmd = format!("draw {} {} {} {} 120", pos.x, pos.y, pos.z, field.fluid);
    let add = "field_add -120 45 light_gas 1200 400";
    let rev = world.submit(raw_cmd(1, 0, &draw_cmd)).unwrap().revision;
    let rev = world.submit(raw_cmd(2, rev, add)).unwrap().revision;
    world.submit(raw_cmd(3, rev, "draw -120 45")).unwrap();
    world.advance(RECOVER_MS + 1_000).unwrap();
    let snap_world = world.snapshot::<FieldSnapshot>().unwrap().1;

    let mut local = Wells::new(SEED, fluid_names().0).with_sharding(2);
    for text in [draw_cmd.as_str(), add, "draw -120 45"] {
        local.command(0, text.as_bytes()).unwrap();
    }
    let mut kept = local.snapshot();
    local.advance(RECOVER_MS + 1_000);
    local.refresh_snapshot(&mut kept);
    assert_eq!(kept, local.snapshot());
    assert_eq!(kept.total_drawn_ml, snap_world.total_drawn_ml);
    assert_eq!((kept.field_count, kept.pumps.len()), (1, 1));

    let mut ledger = Ledger::new();
    let id = FieldId { x: -120, z: 45 };
    let fluid = "light_gas".into();
    let extra = Field {
        id,
        fluid,
        reserve: 1200,
        rate: 400,
    };
    ledger.draw(&field);
    ledger.draw(&extra);
    let mut shards = partition_ledger(&ledger, 3, RECOVER_MS);
    assert_eq!(step_shards(&mut shards, RECOVER_MS, Par::serial()), 0);
    ledger.advance(RECOVER_MS);
    assert_eq!(merge_ledgers(&shards).to_bytes(), ledger.to_bytes());
}

#[test]
fn codec_full_roundtrip_and_rejects_corrupt_or_invalid_payloads() {
    let (names, by_name) = fluid_names();
    let pos = find_flowing_crude();
    let mut sys = Wells::new(SEED, names.clone());
    drill_well(&mut sys, &by_name, pos);
    assert!(sys.draw(pos, by_name[FLOODED], u32::MAX) > 0);
    let g_pos = BlockPos::new(pos.x + 20, pos.y, pos.z);
    sys.set_station(g_pos, Some(Station::Gathering));
    let add = b"field_add 500 -500 water 1500 500";
    sys.command(CYCLE_MS, add).unwrap();
    sys.command(CYCLE_MS, b"draw 500 -500").unwrap();
    let saved = sys.save();

    let mut back = Wells::new(SEED, names.clone());
    back.load(&saved).unwrap();
    assert_eq!(
        (back.save(), back.drilled(pos)),
        (saved.clone(), sys.drilled(pos))
    );
    assert_eq!(back.lifted_cycles(pos, Method::Water), 1);
    assert_eq!(back.layout(), sys.layout());

    // 截断、多余尾字节、空载荷、非法字段与错误版本/种子均须原子拒收。
    let before = back.save();
    let mut trailing = saved.clone();
    trailing.push(0xAA);
    let mut bad_station = saved.clone();
    if let Some(last) = bad_station.last_mut() {
        *last = 99;
    }
    let mut bf = Writer::new();
    bf.u64(0).u64(0).bytes(&Ledger::new().to_bytes());
    bf.u32(1).u64(1).u64(2).str("").u32(100).u32(4).u32(0);
    let bad_buf = bf.finish();
    let mid = saved.len() / 2;
    let cases = [
        &[][..],
        &saved[..mid],
        &saved[..saved.len() - 1],
        &trailing,
        &bad_station,
        &bad_buf,
    ];
    for bad in cases {
        assert!(back.load(bad).is_err());
    }
    assert!(back.restore(99, &saved).is_err());
    assert!(Wells::new(SEED + 1, names).load(&saved).is_err());
    assert_eq!(back.save(), before);

    for bad in [
        &[0xFF, 0xFE][..],
        b"",
        b"unknown 1 2",
        b"field_add 1 2 w 100 4",
        b"field_add 1 2 w 100 50 x",
    ] {
        assert!(back.command(CYCLE_MS, bad).is_err());
    }
    assert!(back.command(CYCLE_MS - 1, b"draw 500 -500").is_ok());
}

#[test]
fn step_size_independence_and_far_coord_64bit_isolation() {
    let run = |steps: &[u64]| {
        let mut set = ModuleSet::new();
        set.add(FluidFieldModule);
        let mut w = set.build(cfg(1)).unwrap();
        let mut rev = 0;
        let cmds = [
            "field_add 900000000000 -1200000000000 crude_oil 2000 500",
            "draw 900000000000 -1200000000000",
            "field_add 0 0 water 1000 300",
        ];
        for (i, text) in cmds.into_iter().enumerate() {
            rev = w.submit(raw_cmd(i as u64 + 1, rev, text)).unwrap().revision;
        }
        for &dt in steps {
            w.advance(dt).unwrap();
        }
        (w.digest(), w.snapshot::<FieldSnapshot>().unwrap().1.clone())
    };
    let (d_big, s_big) = run(&[RECOVER_MS * 2]);
    assert_eq!(run(&[RECOVER_MS, RECOVER_MS]), (d_big, s_big.clone()));
    let small = [100, 13_900, RECOVER_MS - 14_000, 50, RECOVER_MS - 50];
    assert_eq!(run(&small), (d_big, s_big));

    let (far_x, far_z): (Coord, Coord) = (1_000_000_000_001, -2_000_000_000_003);
    let far_r = field_region(FieldId { x: far_x, z: far_z }, 4);
    assert_eq!((far_r.x, far_r.z), (far_x >> 4, far_z >> 4));
    assert_ne!(far_r, field_region(FieldId { x: 1, z: -3 }, 4));

    let (names, by_name) = fluid_names();
    let pos = find_flowing_crude();
    let mut sys = FluidFieldSystem::new(SEED, names.clone());
    drill_well(&mut sys, &by_name, pos);
    sys.set_station(BlockPos::new(far_x, 40, far_z), Some(Station::Gathering));
    assert!(sys.faults(pos).contains(&Fault::TooFar));
    let cmd_far = format!("field_add {far_x} {far_z} crude_oil 3000 600");
    sys.command(0, cmd_far.as_bytes()).unwrap();
    let saved = sys.save();
    let mut restored = Wells::new(SEED, names);
    restored.load(&saved).unwrap();
    assert_eq!(restored.save(), saved);
    assert_eq!(restored.layout()[0].0, (far_x, far_z));
}
