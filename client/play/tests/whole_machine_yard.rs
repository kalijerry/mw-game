//! 占好几格的整机在画面上：只放主格也会补齐，点哪一格都是同一台，缺一角就整台倒下；
//! 造型随机器状态动，跟着载具走。地形和规则见 `rig_yard`。
#![cfg(feature = "factory")]

mod rig_yard;
use glam::{DVec3, Mat4, Vec3};
use mw_fleet::{BlockUpdate, Heading, VehicleBlocks, VehicleFrame, VehicleView};
use mw_motion::{Pose, Quat};
use mw_scene::voxel::{rig::crowd::Viewpoint, rig::Look, Frustum};
use mw_world::BlockPos;
use rig_yard::Yard;

const HOME: BlockPos = BlockPos::new(8, 4, 8);

#[test]
fn machines_behind_the_camera_and_far_away_are_left_out() {
    let at = HOME;
    let mut yard = Yard::new(at);
    yard.put(at, "press_t3");
    yard.show();
    let home = DVec3::new(at.x as f64, at.y as f64, at.z as f64);
    let mut count = |away: f32, facing: Vec3| {
        let eye = home + DVec3::X * f64::from(away);
        let look = Mat4::look_to_rh(Vec3::ZERO, facing, Vec3::Y);
        let frustum = Frustum::from_view_proj(Mat4::perspective_rh(1.2, 1.5, 0.1, 500.) * look);
        yard.view.rig_stands_seen(&Viewpoint { eye, frustum }).len()
    };
    assert_eq!(count(150., Vec3::NEG_X), 1, "远处在画面里");
    assert_eq!(count(150., Vec3::X), 0, "远处在背后");
    assert_eq!(count(20., Vec3::X), 1, "近处在背后，影子还可能看得见");
}

#[test]
fn a_windmill_turns_in_the_open_and_drives_the_machine_at_its_foot() {
    let at = HOME;
    let mut yard = Yard::new(at);
    yard.put(at, "wind_hub");
    let mill = at.offset([1, 0, 0]);
    yard.put(mill, "crusher");
    yard.advance(2_000);
    yard.show();
    assert_eq!(
        yard.view.machine_home(at.offset([1, 3, 0])),
        at,
        "叶片那一格也是风机"
    );
    assert_eq!(yard.view.machine_home(mill), mill, "立柱脚边放得下机器");
    let look = |yard: &mut Yard| {
        // 造型从占地的西北角算起，风机的在粉碎机西边。
        let stands = yard.tell(&[at, mill]);
        let west = |a: &f64, b: &f64| a.total_cmp(b);
        let hub = stands
            .iter()
            .min_by(|a, b| west(&a.placed.at[0], &b.placed.at[0]));
        hub.expect("风机有造型").placed.look
    };
    assert_eq!(look(&mut yard), Look::Run, "没人用它的力，叶片照样转");
    let ind = &mut yard.state.industry;
    let ore = ind.items().id("copper_ore").unwrap().0;
    let dust = ind.items().id("copper_dust").unwrap().0;
    ind.with_machine(mill, |m| m.input.insert(ore, 2));
    yard.advance(20_000);
    let made = yard
        .state
        .industry
        .read_machine(mill, |m| m.output.count(dust));
    assert!(made.unwrap() > 0, "风机直接带动旁边的粉碎机");
    yard.put(at.offset([0, 6, 0]), "stone");
    yard.advance(1_000);
    yard.show();
    assert_eq!(look(&mut yard), Look::Idle, "盖上顶就停");
}

#[test]
fn a_machine_on_a_vehicle_is_drawn_where_the_vehicle_is() {
    // 车只有两格：底下一块石头，上面一台粉碎机。
    let core = HOME;
    let spot = core.offset([0, 1, 0]);
    let mut yard = Yard::new(core);
    yard.put(core, "stone");
    yard.put(spot, "crusher");
    yard.show();
    assert_eq!(yard.view.rig_stands().len(), 1);

    // 出发：世界里的方块撤走，之后按服务端说的车辆姿态画。
    yard.put(spot, "air");
    yard.put(core, "air");
    yard.show();
    let inside = [0.0, 1.0, 0.0];
    let blocks = VehicleBlocks {
        names: vec!["base:stone".into(), "base:crusher".into()],
        cells: vec![([0, 0, 0], 0), ([0, 1, 0], 1)],
    };
    let mut leaned: f32 = 0.;
    for step in 0..60u64 {
        let t = step as f64;
        let pose = Pose {
            at: [8.0 + t * 0.05, 12.0 - t * 0.1, 8.0],
            turn: Quat::about([0.0, 0.0, 1.0], t * 0.004),
            velocity: [0.0; 3],
            spin: [0.0; 3],
        };
        let view = VehicleView {
            key: 1,
            revision: 1,
            core: Some([0, 0, 0]),
            heading: Heading::North,
            driver: None,
            levers: [0.0; 3],
            pose,
            blocks: (step == 0).then(|| BlockUpdate::whole(1, blocks.clone())),
            telemetry: None,
        };
        yard.view.apply_remote_vehicles(&VehicleFrame {
            now_ms: 1_000 + step * 50,
            dim: "base:overworld".into(),
            vehicles: vec![view],
            ..VehicleFrame::default()
        });
        yard.view.frame(&Default::default(), 0.05);
        let eye = yard.view.player().body.pos.as_vec3();
        yard.view.space_draws(eye, 1000.);
        let stands = yard.view.rig_stands();
        let [stand] = stands[..] else {
            panic!("车上那台应当还画着，而且只画一台：{stands:?}");
        };
        let shown = yard.view.vehicle_pose(mw_fleet::SpaceKey(1)).unwrap();
        let want = shown.point_out(inside);
        let off = DVec3::from(want).distance(stand.placed.at.into());
        assert!(off < 1e-2, "机器离开了它在车上的那一格：{off}");
        leaned = leaned.max(stand.placed.tilt.angle_between(glam::Quat::IDENTITY));
        assert_eq!(stand.placed.look, Look::Idle, "没料没电，停着不动");
    }
    assert!(leaned > 1e-3, "车歪了，机器跟着歪：{leaned}");
}
