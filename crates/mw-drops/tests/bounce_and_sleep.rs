//! 掉落物弹性回弹、材质配对、18 步休眠唤醒与大气阻尼验收测试。

use mw_coord::Coord;
use mw_drops::{
    DropEnv, DropLocation, Drops, Field, FrameSample, MaterialDef, MaterialId, FLAG_BOUNCED,
    FLAG_ON_GROUND, FLAG_SLEEPING, RADIUS, RECORD_BYTES,
};
use mw_physics::{PhysicsRegistry, DROP_MATERIAL, DROP_MATERIAL_ID, FIXED_DT};

const R: f64 = RADIUS as f64;
const DT: f32 = FIXED_DT as f32;
const PLAIN_MAT: MaterialDef = MaterialDef {
    static_friction: 0.90,
    kinetic_friction: 0.75,
    restitution: 0.0,
};

fn stack_64(_: u32) -> u32 {
    64
}

struct Room {
    has_floor: bool,
    wall_x: Option<Coord>,
    mat_id: &'static str,
}

impl Room {
    fn new(has_floor: bool, wall_x: Option<Coord>, mat_id: &'static str) -> Self {
        Self {
            has_floor,
            wall_x,
            mat_id,
        }
    }
}

impl Field for Room {
    fn solid(&self, c: [Coord; 3]) -> bool {
        (self.has_floor && c[1] < 0) || self.wall_x.is_some_and(|wx| c[0] >= wx)
    }
    fn wet(&self, _: [Coord; 3]) -> bool {
        false
    }
    fn flow(&self, _: [Coord; 3]) -> [f32; 2] {
        [0.0; 2]
    }
    fn material_id(&self, _: [Coord; 3]) -> MaterialId {
        MaterialId(self.mat_id.to_owned())
    }
    fn material(&self, _: [Coord; 3]) -> MaterialDef {
        PLAIN_MAT
    }
}

#[test]
fn default_materials_keep_plain_inelastic_and_ice_friction_unchanged() {
    let reg = PhysicsRegistry::with_defaults();
    let plain = reg
        .material(&MaterialId("base:plain".to_owned()))
        .expect("base:plain");
    let ice = reg
        .material(&MaterialId("base:ice".to_owned()))
        .expect("base:ice");
    let drop_id = MaterialId(DROP_MATERIAL_ID.to_owned());
    assert_eq!(plain.restitution, 0.0);
    assert_eq!(reg.material(&drop_id), Some(DROP_MATERIAL));

    let pair = |s: &str| {
        reg.resolve_pair_strict(&drop_id, &MaterialId(s.to_owned()))
            .unwrap()
    };
    let (p_plain, p_sand, p_mud, p_snow, p_ice) = (
        pair("base:plain"),
        pair("base:sand"),
        pair("base:mud"),
        pair("base:snow"),
        pair("base:ice"),
    );
    assert_eq!(p_plain.static_friction, plain.static_friction);
    assert_eq!(p_plain.kinetic_friction, plain.kinetic_friction);
    assert!(p_ice.restitution > p_plain.restitution);
    assert!(p_plain.restitution > p_sand.restitution);
    assert!(p_sand.restitution > p_snow.restitution);
    assert!(p_snow.restitution > p_mud.restitution);

    let default_ice_s =
        (f64::from(DROP_MATERIAL.static_friction) * f64::from(ice.static_friction)).sqrt() as f32;
    let default_ice_k =
        (f64::from(DROP_MATERIAL.kinetic_friction) * f64::from(ice.kinetic_friction)).sqrt() as f32;
    assert!(p_ice.static_friction >= ice.static_friction.max(default_ice_s));
    assert!(p_ice.kinetic_friction >= ice.kinetic_friction.max(default_ice_k));
}

#[test]
fn floor_and_wall_bounce_decay_and_respect_speed_threshold() {
    let room = Room::new(true, None, "base:plain");
    let mut drops = Drops::new();
    let id = drops
        .spawn([0.5, 2.0 + R, 0.5], [0.0; 3], 1, 1, 0.0)
        .unwrap();
    let (mut prev_vy, mut impacts) = (0.0f32, Vec::new());
    for _ in 0..360 {
        drops.clear_step_pulses();
        drops.tick(DT, &room, &stack_64);
        let d = drops.get(id).unwrap();
        let st = drops.motion_state(id);
        if st.flags & FLAG_BOUNCED != 0 && prev_vy < 0.0 && d.vel[1] > 0.0 {
            impacts.push(st.impact_speed);
        }
        prev_vy = d.vel[1];
    }
    assert!((2..=3).contains(&impacts.len()), "实得回弹次数 {impacts:?}");
    assert!(impacts.windows(2).all(|w| w[1] < w[0]), "{impacts:?}");
    let settled = drops.get(id).unwrap();
    assert_eq!(settled.pos[1], R);
    assert_eq!(settled.vel[1], 0.0);

    let wall_room = Room::new(true, Some(2), "base:plain");
    let mut fast = Drops::new();
    let fid = fast
        .spawn([1.8, 2.0, 0.5], [6.0, 0.0, 0.0], 1, 1, 0.0)
        .unwrap();
    fast.tick(0.05, &wall_room, &stack_64);
    assert!(fast.get(fid).unwrap().vel[0] < 0.0);
    assert_ne!(fast.motion_state(fid).flags & FLAG_BOUNCED, 0);

    let mut slow = Drops::new();
    let sid = slow
        .spawn([1.86, 2.0, 0.5], [0.5, 0.0, 0.0], 1, 1, 0.0)
        .unwrap();
    slow.tick(0.05, &wall_room, &stack_64);
    assert_eq!(slow.get(sid).unwrap().vel[0], 0.0);
    assert_eq!(slow.motion_state(sid).flags & FLAG_BOUNCED, 0);
}

#[test]
fn bounce_pulse_keeps_peak_impact_across_six_substeps() {
    let room = Room::new(true, Some(2), "base:plain");
    let mut drops = Drops::new();
    let id = drops
        .spawn([1.8, R + 0.05, 0.5], [4.0, -12.0, 0.0], 1, 1, 0.0)
        .unwrap();
    drops.clear_step_pulses();
    for _ in 0..6 {
        drops.tick(DT, &room, &stack_64);
    }
    let st = drops.motion_state(id);
    assert_ne!(st.flags & FLAG_BOUNCED, 0);
    assert!(st.impact_speed >= 11.5, "实际 {}", st.impact_speed);
    drops.clear_step_pulses();
    assert_eq!(drops.motion_state(id).flags & FLAG_BOUNCED, 0);
    assert_eq!(drops.motion_state(id).impact_speed, 0.0);
}

#[test]
fn material_pairs_order_rebound_from_ice_to_mud() {
    let bounce_speed = |surface: &'static str| -> f32 {
        let room = Room::new(true, None, surface);
        let mut drops = Drops::new();
        let id = drops
            .spawn([0.5, R + 0.02, 0.5], [0.0, -10.0, 0.0], 1, 1, 0.0)
            .unwrap();
        drops.tick(DT, &room, &stack_64);
        drops.get(id).unwrap().vel[1]
    };
    let (v_ice, v_plain, v_sand, v_snow, v_mud) = (
        bounce_speed("base:ice"),
        bounce_speed("base:plain"),
        bounce_speed("base:sand"),
        bounce_speed("base:snow"),
        bounce_speed("base:mud"),
    );
    assert!(v_ice > v_plain && v_plain > v_sand && v_sand > v_snow && v_snow > v_mud);
}

#[test]
fn sleep_after_18_steps_wake_on_support_loss_frame_accel_api_and_restore() {
    let mut room = Room::new(true, None, "base:plain");
    let mut drops = Drops::new();
    let id = drops.spawn([0.5, R, 0.5], [0.0; 3], 1, 1, 0.0).unwrap();
    for _ in 0..17 {
        drops.tick(DT, &room, &stack_64);
    }
    assert_ne!(drops.motion_state(id).flags & FLAG_ON_GROUND, 0);
    assert_eq!(drops.motion_state(id).flags & FLAG_SLEEPING, 0);

    drops.tick(DT, &room, &stack_64);
    assert_ne!(drops.motion_state(id).flags & FLAG_SLEEPING, 0);
    assert_eq!(drops.get(id).unwrap().vel, [0.0; 3]);

    // 读档后必须恢复为默认唤醒空态，v4 存档格式保持 16B 头 + 60B 单记录。
    let saved = drops.to_bytes();
    assert_eq!(saved.len(), 16 + RECORD_BYTES);
    let mut restored = Drops::new();
    restored.restore(&saved).unwrap();
    assert_eq!(restored.motion_state(id).flags & FLAG_SLEEPING, 0);

    // 挖掉支撑块后至多 6 步（50 ms）轻量复检即唤醒并开始下落。
    room.has_floor = false;
    for _ in 0..6 {
        drops.tick(DT, &room, &stack_64);
    }
    assert_eq!(drops.motion_state(id).flags & FLAG_SLEEPING, 0);
    assert!(drops.get(id).unwrap().pos[1] < R);

    // 重新入睡后参考系开始加速，立即唤醒。
    room.has_floor = true;
    drops.transfer_to(id, DropLocation::overworld(), [0.5, R, 0.5], [0.0; 3]);
    for _ in 0..18 {
        drops.tick(DT, &room, &stack_64);
    }
    assert_ne!(drops.motion_state(id).flags & FLAG_SLEEPING, 0);
    let accel_env = DropEnv::vacuum(FrameSample {
        time_ms: 0,
        origin: [0.0; 3],
        gravity_local: [0.0, -20.0, 0.0],
        origin_accel_local: [8.0, 0.0, 0.0],
        spin_local: [0.0; 3],
        spin_accel_local: [0.0; 3],
    });
    drops.tick_with_env(DT, &accel_env, &room, &stack_64);
    assert_eq!(drops.motion_state(id).flags & FLAG_SLEEPING, 0);

    // 显式唤醒 API 立即清除休眠态。
    for _ in 0..18 {
        drops.tick(DT, &room, &stack_64);
    }
    assert_ne!(drops.motion_state(id).flags & FLAG_SLEEPING, 0);
    drops.wake_drop(id);
    assert_eq!(drops.motion_state(id).flags & FLAG_SLEEPING, 0);
}

#[test]
fn air_drag_damps_overworld_while_vacuum_stays_zero_drag_and_ring_stays_awake() {
    let empty = Room::new(false, None, "base:plain");
    let mut air = Drops::new();
    let aid = air
        .spawn([0.5, 50.0, 0.5], [8.0, 0.0, -4.0], 1, 1, 0.0)
        .unwrap();
    let mut vac = Drops::new();
    let vid = vac
        .spawn([0.5, 50.0, 0.5], [8.0, 0.0, -4.0], 1, 1, 0.0)
        .unwrap();
    let vac_env = DropEnv::vacuum(FrameSample::stationary(0, [0.0, -20.0, 0.0]));
    for _ in 0..120 {
        air.tick(DT, &empty, &stack_64);
        vac.tick_with_env(DT, &vac_env, &empty, &stack_64);
    }
    let (a, v) = (air.get(aid).unwrap(), vac.get(vid).unwrap());
    assert!(a.vel[0] > 0.0 && a.vel[0] < 6.0, "vx={}", a.vel[0]);
    assert!(a.vel[2] < 0.0 && a.vel[2] > -3.0, "vz={}", a.vel[2]);
    assert_eq!(v.vel[0], 8.0);
    assert_eq!(v.vel[2], -4.0);

    let ring_wall = Room::new(false, Some(51), "base:plain");
    let ring_env = DropEnv::vacuum(FrameSample {
        time_ms: 0,
        origin: [0.0; 3],
        gravity_local: [0.0; 3],
        origin_accel_local: [0.0; 3],
        spin_local: [0.0, 0.0, 0.2],
        spin_accel_local: [0.0; 3],
    });
    let mut ring = Drops::new();
    let rid = ring
        .spawn([51.0 - R, 0.0, 0.0], [0.0; 3], 1, 1, 0.0)
        .unwrap();
    for _ in 0..30 {
        ring.tick_with_env(DT, &ring_env, &ring_wall, &stack_64);
    }
    assert_eq!(ring.motion_state(rid).flags & FLAG_SLEEPING, 0);
    assert!(ring.get(rid).unwrap().vel[0].abs() < 1e-5);
}
