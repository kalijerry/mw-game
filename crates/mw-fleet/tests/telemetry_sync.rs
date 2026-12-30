//! `mw:hydro\0` 存档往返、旧版 V1/V2 兼容读档、联机遥测镜像同步与 `120 Hz` 步长对齐测试。
mod common;
mod telemetry_state;
use common::{Yard, CAR};
use mw_fleet::{
    decode_note, extract_hydro, BlockUpdate, Controls, Fleet, Heading, Playback, Spaces,
    TelemetryView, Tune, VehicleBlocks, VehicleFrame, VehicleView, NOTE_VERSION, PHYSICS_HZ,
};
use mw_motion::{Pose, Quat};
use mw_save::Writer;
use mw_world::{coord, BlockPos, BlockRegistry};

#[test]
fn fleet_step_aligns_with_120hz_physics_clock() {
    assert_eq!(PHYSICS_HZ, 120);
    let mut y = Yard::new();
    let core = y.car(CAR);
    let _key = y.launch(core, Heading::North).unwrap();
    // 首次步进锚定 `done = y.ms * 120 / 1000`。
    y.fleet.step(&y.world, &mut y.spaces, &y.catalog, y.ms);
    let before = y.fleet.steps();
    y.fleet.step(&y.world, &mut y.spaces, &y.catalog, y.ms + 50);
    assert_eq!(y.fleet.steps() - before, 6);
}

#[test]
fn hydro_note_roundtrip_preserves_flood_mass_and_com_for_flooded_boat() {
    let mut y = Yard::new();
    let water = y.id("base:water");
    let planks = y.id("base:planks");
    let core = y.id("base:vehicle_core");
    // 准备一片水池，把敞口木船放到略低水位处使其真实进水。
    let base = BlockPos::new(10, coord(3), 10);
    for x in -10..=10 {
        for z in -10..=10 {
            y.set(BlockPos::new(base.x + x, coord(2), base.z + z), water);
            y.set(BlockPos::new(base.x + x, coord(3), base.z + z), water);
        }
    }
    // 3x2x5 敞口木船，中间 1x1x3 形成内腔舱室。
    for x in -1..=1 {
        for z in -2..=2 {
            y.set(BlockPos::new(base.x + x, coord(3), base.z + z), planks);
            let wall = x.abs() == 1 || z.abs() == 2;
            if wall {
                let b = if x == 0 && z == 2 { core } else { planks };
                y.set(BlockPos::new(base.x + x, coord(4), base.z + z), b);
            }
        }
    }
    let ship_core = BlockPos::new(base.x, coord(4), base.z + 2);
    let key = y.launch(ship_core, Heading::North).unwrap();
    // 推进一小段时间并写入存档。
    y.run(0.4);
    let st_before = y.fleet.status(key).unwrap();
    let save_ms = y.ms;
    y.fleet.write_notes_at(&mut y.spaces, save_ms, "base:main");

    let note = decode_note(y.spaces.get(key).unwrap().note())
        .unwrap()
        .unwrap();
    assert_eq!(note.version, NOTE_VERSION);
    let hydro = note.hydro().unwrap().expect("mw:hydro block written");
    assert!((hydro.flood_mass - st_before.telemetry.flood_mass).abs() < 1e-4);
    assert!((hydro.draft - st_before.telemetry.draft).abs() < 1e-4);
    assert!((hydro.freeboard - st_before.telemetry.freeboard).abs() < 1e-4);

    // 读档至全新车队并推进 1 步以触发解冻与记忆恢复，验证重心/进水质量精确一致。
    let mut restored = Fleet::new(Tune::default());
    assert!(restored
        .restore_in(&y.spaces, &y.catalog, "base:main")
        .is_empty());
    restored.step(&y.world, &mut y.spaces, &y.catalog, save_ms + 10);
    let st_after = restored.status(key).unwrap();
    assert!((st_after.telemetry.flood_mass - st_before.telemetry.flood_mass).abs() < 1e-4);
    for i in 0..3 {
        assert!((st_after.center[i] - st_before.center[i]).abs() < 1e-4);
    }
}

#[test]
fn legacy_v1_and_v2_notes_without_hydro_decode_safely() {
    let pose = Pose {
        at: [1.0, 2.0, 3.0],
        turn: Quat::IDENTITY,
        velocity: [0.0; 3],
        spin: [0.0; 3],
    };
    // V1 无扩展区
    let mut v1 = Writer::new();
    v1.str("vehicle").u8(1).u8(Heading::North.code());
    for v in pose
        .at
        .iter()
        .chain(&pose.turn.0)
        .chain(&pose.velocity)
        .chain(&pose.spin)
    {
        v1.u64(v.to_bits());
    }
    v1.u32(1).u32(0.5f32.to_bits());
    let n1 = decode_note(&v1.finish()).unwrap().unwrap();
    assert_eq!(n1.hydro().unwrap(), None);

    // V2 含未知扩展字节但不含 mw:hydro\0
    let mut v2 = Writer::new();
    v2.str("vehicle").u8(2).u8(Heading::North.code());
    for v in pose
        .at
        .iter()
        .chain(&pose.turn.0)
        .chain(&pose.velocity)
        .chain(&pose.spin)
    {
        v2.u64(v.to_bits());
    }
    v2.u64(1000).str("base:main");
    let c = Controls::default();
    v2.u32(c.throttle.to_bits())
        .u32(c.steer.to_bits())
        .u32(c.lift.to_bits())
        .u8(u8::from(c.brake))
        .u8(u8::from(c.manned))
        .u32(0)
        .u32(0)
        .bytes(b"custom:ext");
    let n2 = decode_note(&v2.finish()).unwrap().unwrap();
    assert_eq!(n2.hydro().unwrap(), None);
    assert_eq!(n2.extensions, b"custom:ext");
    assert_eq!(extract_hydro(b"mw:loose\0").unwrap(), None);
}

#[test]
fn playback_mirrors_server_telemetry_and_warnings() {
    let mut y = Yard::new();
    let core = y.car(CAR);
    let key = y.launch(core, Heading::North).unwrap();
    let cells = y.spaces.get(key).unwrap().cells();
    let name = |id| y.registry.def(id).unwrap().name.clone();
    let blocks = VehicleBlocks {
        names: cells.iter().map(|(_, id)| name(*id)).collect(),
        cells: (0..)
            .zip(&cells)
            .map(|(i, (p, _))| ([p.x, p.y, p.z], i))
            .collect(),
    };
    let snap = TelemetryView {
        mass: 120.5,
        ias: 30.0,
        tas: 32.0,
        aoa_deg: 19.5,
        rho_air: 0.026,
        draft: 1.4,
        freeboard: 0.8,
        displacement: 120.5,
        flood_pct: 0.25,
        flood_mass: 15.0,
        gm_transverse: 1.2,
        gm_longitudinal: 5.0,
        stall_warn: true,
        capsize_warn: true,
        asleep: false,
        com: [0.0, 1.0, 0.0],
        col: [0.0, 2.0, 1.1],
        cot: [0.0, 1.5, -2.0],
        cob: [0.0, 0.7, 0.0],
        cod: [0.0, 1.2, 0.3],
        total_lift: 2000.0,
        total_drag: 150.0,
        total_thrust: 400.0,
        total_buoyancy: 1800.0,
        takeoff: Some(27.5),
        heat: 0.0,
        buoyant: 0.0,
    };
    let frame = VehicleFrame {
        now_ms: 1000,
        vehicles: vec![VehicleView {
            key: key.0,
            revision: 1,
            core: y.fleet.core(key).map(|p| [p.x, p.y, p.z]),
            heading: Heading::North,
            driver: Some(1),
            levers: [0.0; 3],
            pose: y.fleet.pose(key).unwrap(),
            blocks: Some(BlockUpdate::Page {
                base: 1,
                after: None,
                last: true,
                blocks,
            }),
            telemetry: Some(snap),
        }],
        ..VehicleFrame::default()
    };
    let (mut fleet, mut spaces) = (Fleet::new(Tune::default()), Spaces::new());
    let mut playback = Playback::default();
    let find = |n: &str| y.registry.lookup(n);
    playback.take(&mut fleet, &mut spaces, &y.catalog, &frame, &find);

    let st = fleet.status(key).expect("mirrored status available");
    assert!(st.telemetry.stall_warn);
    assert!(st.telemetry.capsize_warn);
    assert!((st.flood - 0.25).abs() < 1e-6);
    assert!((st.telemetry.flood_pct - 0.25).abs() < 1e-6);
    assert!((st.telemetry.static_margin - 1.1).abs() < 1e-5);
    assert_eq!(fleet.centers(key).unwrap().col.pos, [0.0, 2.0, 1.1]);
}
