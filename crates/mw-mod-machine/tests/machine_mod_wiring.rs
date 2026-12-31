//! 加工机器模组层接线、步长确定性、编解码严格校验与 64 位坐标集成测试。

mod kit;
use kit::cmd;
use mw_mod_machine::{
    AllocStrategy, MachineModule, MachineSnapshot, MachineSystem, RecipeSpec, MACHINE_ID, MANIFEST,
};
use mw_power::PowerSnapshot;
use mw_runtime::{Builder, Context, Module, ModuleSet, Stage, System, Wake, WorldConfig};
use mw_structure::StructureChanged;
use mw_world::{from_i64, BlockPos, Coord, HORIZONTAL_LIMIT};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};

fn cfg() -> WorldConfig {
    WorldConfig {
        seed: 73,
        tick_ms: 50,
        threads: 1,
    }
}

fn recipe(id: u32, name: &str, inputs: Vec<(u32, u32)>, outputs: Vec<(u32, u32)>) -> RecipeSpec {
    RecipeSpec {
        id,
        name: name.into(),
        min_tier: 1,
        inputs,
        outputs,
        duration_ms: 800,
        power: 20,
    }
}

fn base_recipes() -> Vec<RecipeSpec> {
    vec![
        recipe(10, "base:wire_cut_rod", vec![(1, 2)], vec![(2, 1)]),
        recipe(11, "base:press_plate", vec![(2, 1)], vec![(3, 1)]),
    ]
}

fn snap(w: &mw_runtime::World) -> (u64, MachineSnapshot) {
    let (rev, s) = w.snapshot::<MachineSnapshot>().unwrap();
    (rev, s.clone())
}

fn exec(w: &mut mw_runtime::World, op: &mut u64, rev: &mut u64, payload: &str) -> Vec<u8> {
    *op += 1;
    let out = w.submit(cmd(MACHINE_ID, *op, *rev, payload)).unwrap();
    *rev = out.revision;
    out.output
}

struct MockPower(Arc<[AtomicU64; 4]>);

impl System for MockPower {
    type Snapshot = PowerSnapshot;
    fn name(&self) -> &'static str {
        "base:power"
    }
    fn stage(&self) -> Stage {
        Stage::PreSim
    }
    fn first_wake(&self) -> Wake {
        Wake::EveryTick
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        ctx.emit(StructureChanged {
            formed: self.0[2].load(Ordering::Relaxed) as usize,
            tracked: self.0[3].load(Ordering::Relaxed) as usize,
        });
        ctx.changed();
        Wake::EveryTick
    }
    fn snapshot(&self) -> PowerSnapshot {
        PowerSnapshot {
            available: self.0[0].load(Ordering::Relaxed),
            requested: 20,
            granted: self.0[1].load(Ordering::Relaxed),
            delivered: 0,
        }
    }
    fn save(&self) -> Vec<u8> {
        Vec::new()
    }
    fn restore(&self, _: u32, _: &[u8]) -> Result<Self, String> {
        Err("不支持恢复".into())
    }
}

impl Module for MockPower {
    fn id(&self) -> &'static str {
        "base:power"
    }
    fn build(&self, b: &mut Builder) -> Result<(), mw_runtime::BuildError> {
        b.system(Self(Arc::clone(&self.0)))
    }
}

#[test]
fn module_build_registers_recipes_and_rejects_invalid_specs() {
    assert_eq!(MANIFEST.id, "machine");
    assert_eq!(MANIFEST.domains, &[MACHINE_ID]);
    assert_eq!(MANIFEST.namespaces, &["machine"]);

    let mut ok = ModuleSet::new();
    ok.add(MachineModule::new(AllocStrategy::Flow, base_recipes()));
    assert!(ok.build(cfg()).is_ok());

    let mut bad_dur = recipe(1, "base:zero_dur", vec![(1, 1)], vec![(2, 1)]);
    bad_dur.duration_ms = 0;
    for invalid in [
        vec![bad_dur],
        vec![recipe(1, "", vec![(1, 1)], vec![(2, 1)])],
        vec![
            recipe(7, "base:first_op", vec![(1, 1)], vec![(2, 1)]),
            recipe(7, "base:second_op", vec![(2, 1)], vec![(3, 1)]),
        ],
    ] {
        let mut set = ModuleSet::new();
        set.add(MachineModule::new(AllocStrategy::Flow, invalid));
        assert!(set.build(cfg()).is_err());
    }

    // wired 模式拒绝手动 power 命令，需走方块电网接线。
    let mut wired = ModuleSet::new();
    wired.add(MachineModule::new(AllocStrategy::Flow, base_recipes()).wired());
    let mut w = wired.build(cfg()).unwrap();
    assert!(w.submit(cmd(MACHINE_ID, 1, 0, "power 100")).is_err());
}

#[test]
fn external_power_snapshot_and_structure_event_wiring() {
    let shared = Arc::new([
        AtomicU64::new(150),
        AtomicU64::new(120),
        AtomicU64::new(3),
        AtomicU64::new(5),
    ]);
    let mut set = ModuleSet::new();
    set.add(MockPower(Arc::clone(&shared)));
    set.add(MachineModule::new(AllocStrategy::Flow, base_recipes()));
    let mut w = set.build(cfg()).unwrap();

    let (mut op, mut rev) = (0, 0);
    for p in [
        "place_machine 0 1 0 1 1 64",
        "insert 0 1 0 1 4",
        "order 0 1 0 10 2",
    ] {
        exec(&mut w, &mut op, &mut rev, p);
    }
    w.advance(400).unwrap();
    let (_, mid) = snap(&w);
    assert_eq!((mid.power_available, mid.power_granted), (150, 120));
    assert_eq!((mid.structures_formed, mid.structures_tracked), (3, 5));
    let p_mid = mid.machines[0].progress_ms.unwrap();
    assert!(p_mid > 0 && p_mid < 800);

    // 断电期间保持已有进度，不推进产出；恢复供电后完成两批。
    shared[1].store(0, Ordering::Relaxed);
    w.advance(500).unwrap();
    let (_, paused) = snap(&w);
    assert_eq!(
        (paused.power_granted, paused.machines[0].output_total),
        (0, 0)
    );
    assert_eq!(paused.machines[0].progress_ms, Some(p_mid));

    shared[1].store(120, Ordering::Relaxed);
    w.advance(2_000).unwrap();
    assert_eq!(snap(&w).1.machines[0].output_total, 2);
}

#[test]
fn command_validation_cancel_and_remove_receipt() {
    let mut set = ModuleSet::new();
    set.add(MachineModule::new(AllocStrategy::Flow, base_recipes()));
    let mut w = set.build(cfg()).unwrap();

    let (mut op, mut rev) = (0, 0);
    exec(&mut w, &mut op, &mut rev, "place_machine 5 2 5 1 1 32");
    assert!(w
        .submit(cmd(MACHINE_ID, 2, rev, "place_machine 5 2 5 1 1 32"))
        .is_err());
    exec(&mut w, &mut op, &mut rev, "order 5 2 5 10 1");
    exec(&mut w, &mut op, &mut rev, "cancel 5 2 5");
    w.advance(50).unwrap();
    let (next_rev, cur) = snap(&w);
    rev = next_rev;
    assert_eq!(cur.machines[0].blocked.as_deref(), Some("no_order"));

    for p in ["insert 5 2 5 1 6", "order 5 2 5 10 2", "power 100"] {
        exec(&mut w, &mut op, &mut rev, p);
    }
    w.advance(400).unwrap();
    rev = snap(&w).0;
    let receipt = exec(&mut w, &mut op, &mut rev, "remove_machine 5 2 5");
    // 6 件原料分布在输入槽与在制批次中，拆机回执合计返还 6 件。
    assert_eq!(receipt, 6u32.to_le_bytes().to_vec());
    assert!(snap(&w).1.machines.is_empty());

    let sys = MachineSystem::empty(AllocStrategy::Flow);
    for bad in [
        b"" as &[u8],
        b"\xff\xfe",
        b"unknown_op 1",
        b"power 10 extra",
        b"place_machine 0 0 0 8 1 32",
        b"place_machine 0 0 0 1 0 32",
        b"place_machine 0 0 0 1 1 0",
        b"order 0 0 0 1 0",
    ] {
        assert!(sys.preflight_command(0, 1, bad).is_err());
    }
}

#[test]
fn step_schedule_determinism_and_sorted_snapshot() {
    let run = |steps: &[u64]| {
        let mut set = ModuleSet::new();
        set.add(MachineModule::new(AllocStrategy::Flow, base_recipes()));
        let mut w = set.build(cfg()).unwrap();
        let (mut op, mut rev) = (0, 0);
        for p in [
            "power 200",
            "place_machine 4 1 2 1 1 64",
            "place_machine 1 1 2 1 1 64",
            "insert 4 1 2 1 6",
            "insert 1 1 2 1 6",
            "order 4 1 2 10 3",
            "order 1 1 2 10 3",
            "place_furnace 6 0 0 40 1 1500 1000 20",
            "furnace_bricks 6 0 0 2",
            "furnace_order 6 0 0 1 1500",
            "place_rack 8 0 0 2 600",
            "rack_put 8 0 0 2",
        ] {
            exec(&mut w, &mut op, &mut rev, p);
        }
        for &dt in steps {
            w.advance(dt).unwrap();
        }
        (w.digest(), snap(&w).1)
    };

    let (d_jump, s_jump) = run(&[2_400]);
    let (d_uni, s_uni) = run(&vec![50; 48]);
    let (d_uneven, s_uneven) = run(&[70, 130, 50, 150, 200, 100, 300, 400, 120, 80, 250, 550]);
    assert_eq!((d_uni, &s_uni), (d_jump, &s_jump));
    assert_eq!((d_uneven, &s_uneven), (d_jump, &s_jump));
    assert!(s_jump.machines[0].pos < s_jump.machines[1].pos);
}

#[test]
fn state_codec_roundtrip_rejects_corrupt_payloads_and_keeps_64bit_coords() {
    let edge = from_i64(HORIZONTAL_LIMIT).unwrap();
    let far_m = BlockPos::new(edge, 2, -edge);
    let far_f = BlockPos::new(40_000_000, 0, -40_000_000);
    let far_r = BlockPos::new(edge, 0, 100);

    let mut sys = MachineSystem::empty(AllocStrategy::Flow);
    let oob = format!("remove_machine {} 0 0", Coord::MIN);
    assert!(sys.preflight_command(0, 1, oob.as_bytes()).is_err());
    for line in [
        "power 200".into(),
        format!("place_machine {} {} {} 1 1 64", far_m.x, far_m.y, far_m.z),
        format!(
            "place_furnace {} {} {} 40 1 1500 1000 20",
            far_f.x, far_f.y, far_f.z
        ),
        format!("furnace_bricks {} {} {} 3", far_f.x, far_f.y, far_f.z),
        format!("place_rack {} {} {} 2 500", far_r.x, far_r.y, far_r.z),
        format!("rack_put {} {} {} 2", far_r.x, far_r.y, far_r.z),
    ] {
        sys.command(0, line.as_bytes()).unwrap();
    }

    let saved = sys.save();
    let restored = sys.restore(sys.version(), &saved).unwrap();
    assert_eq!(restored.save(), saved);
    let s = restored.snapshot();
    assert_eq!(s.machines[0].pos, far_m);
    assert_eq!(s.furnaces[0].pos, far_f);
    assert_eq!(s.racks[0].pos, far_r);

    let ver = sys.version();
    assert!(sys.restore(ver + 1, &saved).is_err());
    assert!(sys.restore(ver, &[]).is_err());
    assert!(sys.restore(ver, &saved[..saved.len() - 1]).is_err());
    let mut extra = saved.clone();
    extra.push(0);
    assert!(sys.restore(ver, &extra).is_err());
    let mut bad_ext = saved;
    bad_ext[16] = 2;
    assert!(sys.restore(ver, &bad_ext).is_err());
}
