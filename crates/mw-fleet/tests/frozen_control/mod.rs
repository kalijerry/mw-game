//! 冻结期间的控制指令、断线作废排队输入与镜像保护回归测试。
use super::common::{Yard, CAR};
use mw_fleet::{
    decode_note, BlockUpdate, Controls, Fleet, Heading, Playback, SpaceKey, Spaces, Tune,
    VehicleBlocks, VehicleFrame, VehicleView,
};
use mw_world::BlockRegistry;

fn drive_full() -> Controls {
    Controls {
        throttle: 1.0,
        manned: true,
        brake: false,
        ..Default::default()
    }
}

fn mirror_frame(y: &Yard, key: SpaceKey, now_ms: u64, controls: Controls) -> VehicleFrame {
    let cells = y.spaces.get(key).unwrap().cells();
    let name = |id| y.registry.def(id).unwrap().name.clone();
    let blocks = VehicleBlocks {
        names: cells.iter().map(|(_, id)| name(*id)).collect(),
        cells: (0..)
            .zip(&cells)
            .map(|(i, (p, _))| ([p.x, p.y, p.z], i))
            .collect(),
    };
    VehicleFrame {
        now_ms,
        vehicles: vec![VehicleView {
            key: key.0,
            revision: 1,
            core: y.fleet.core(key).map(|p| [p.x, p.y, p.z]),
            heading: y.fleet.heading(key).unwrap(),
            driver: Some(1),
            levers: [controls.throttle, controls.steer, controls.lift],
            pose: y.fleet.pose(key).unwrap(),
            blocks: Some(BlockUpdate::Page {
                base: 1,
                after: None,
                last: true,
                blocks,
            }),
            telemetry: None,
        }],
        ..VehicleFrame::default()
    }
}

#[test]
fn leave_while_frozen() {
    let mut y = Yard::new();
    let core = y.car(CAR);
    let key = y.launch(core, Heading::North).unwrap();
    y.fleet.control(key, drive_full());
    y.run(0.50);
    let cp = CAR.chunk();
    let chunk = y.world.remove_chunk(cp).unwrap();
    y.run(0.10);
    assert!(y.fleet.status(key).is_none());
    y.fleet.control(key, Controls::default());
    y.world.insert_chunk(cp, chunk);
    y.run(2.0);
    assert_eq!(y.fleet.controls(key), Some(Controls::default()));
    assert!(y.fleet.pose(key).unwrap().velocity[2].abs() < 0.5);
}

#[test]
fn leave_while_frozen_matches_leave_before_freeze() {
    let mut before = Yard::new();
    let mut during = Yard::new();
    let c_before_core = before.car(CAR);
    let c_during_core = during.car(CAR);
    let k_before = before.launch(c_before_core, Heading::North).unwrap();
    let k_during = during.launch(c_during_core, Heading::North).unwrap();
    before.fleet.control(k_before, drive_full());
    during.fleet.control(k_during, drive_full());
    before.run(0.50);
    during.run(0.50);

    let cp = CAR.chunk();
    before.fleet.control(k_before, Controls::default());
    let c_before = before.world.remove_chunk(cp).unwrap();
    let c_during = during.world.remove_chunk(cp).unwrap();
    before.run(0.10);
    during.run(0.10);
    assert!(before.fleet.status(k_before).is_none());
    assert!(during.fleet.status(k_during).is_none());
    during.fleet.control(k_during, Controls::default());
    assert_eq!(during.fleet.controls(k_during), Some(Controls::default()));

    before.world.insert_chunk(cp, c_before);
    during.world.insert_chunk(cp, c_during);
    before.run(2.0);
    during.run(2.0);

    let p_before = before.fleet.pose(k_before).unwrap();
    let p_during = during.fleet.pose(k_during).unwrap();
    assert_eq!(during.fleet.controls(k_during), Some(Controls::default()));
    assert_eq!(
        before.fleet.controls(k_before),
        during.fleet.controls(k_during)
    );
    assert!((p_before.at[2] - p_during.at[2]).abs() < 1e-6);
    assert!((p_before.velocity[2] - p_during.velocity[2]).abs() < 1e-6);
}

#[test]
fn disconnect_while_frozen_clears_queued_inputs_and_persists_brake() {
    let mut y = Yard::new();
    let core = y.car(CAR);
    let key = y.launch(core, Heading::North).unwrap();
    y.fleet.control(key, drive_full());
    y.run(0.50);
    let step_now = y.fleet.steps();
    let cp = CAR.chunk();
    let chunk = y.world.remove_chunk(cp).unwrap();
    y.run(0.10);
    assert!(y.fleet.status(key).is_none());

    // 模拟断线前尚有排队的加速输入，随后断线拉手刹。
    y.fleet.plan(
        key,
        [
            (step_now + 10, drive_full()),
            (step_now + 30, drive_full()),
            (step_now + 60, drive_full()),
        ],
    );
    y.fleet.control(key, Controls::default());
    assert_eq!(y.fleet.controls(key), Some(Controls::default()));

    // 冻结期间落盘应记录手刹状态，而非旧油门。
    y.fleet.write_notes(&mut y.spaces);
    let note = decode_note(y.spaces.get(key).unwrap().note())
        .unwrap()
        .unwrap();
    assert_eq!(note.memory.controls, Controls::default());

    y.world.insert_chunk(cp, chunk);
    y.run(2.0);
    assert_eq!(y.fleet.controls(key), Some(Controls::default()));
    assert!(y.fleet.pose(key).unwrap().velocity[2].abs() < 0.5);
}

#[test]
fn frozen_control_sanitizes_non_finite_and_out_of_range() {
    let mut y = Yard::new();
    let core = y.car(CAR);
    let key = y.launch(core, Heading::North).unwrap();
    let cp = CAR.chunk();
    let _chunk = y.world.remove_chunk(cp).unwrap();
    y.run(0.10);
    assert!(y.fleet.status(key).is_none());

    y.fleet.control(
        key,
        Controls {
            throttle: f32::NAN,
            steer: 2.5,
            lift: -3.0,
            brake: true,
            manned: false,
        },
    );
    assert_eq!(
        y.fleet.controls(key),
        Some(Controls {
            throttle: 0.0,
            steer: 1.0,
            lift: -1.0,
            brake: true,
            manned: false,
        })
    );
    y.fleet.write_notes(&mut y.spaces);
    assert!(decode_note(y.spaces.get(key).unwrap().note()).is_ok());
}

#[test]
fn mirrored_vehicle_ignores_local_control() {
    let mut server = Yard::new();
    let core = server.car(CAR);
    let key = server.launch(core, Heading::North).unwrap();
    let server_controls = drive_full();
    server.fleet.control(key, server_controls);
    server.run(0.20);

    let (mut client_fleet, mut client_spaces) = (Fleet::new(Tune::default()), Spaces::new());
    let mut playback = Playback::default();
    let find = |n: &str| server.registry.lookup(n);
    let frame = mirror_frame(&server, key, 1000, server_controls);
    playback.take(
        &mut client_fleet,
        &mut client_spaces,
        &server.catalog,
        &frame,
        &find,
    );

    let expected = client_fleet.controls(key);
    assert_eq!(expected, Some(server_controls));
    client_fleet.control(key, Controls::default());
    assert_eq!(client_fleet.controls(key), expected);
}
