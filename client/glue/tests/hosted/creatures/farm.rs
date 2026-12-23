//! 农事的按键操作：按住右键扫着开垦、潜行开一片、种各种作物、还有采野生植物。
//! 生长、掉落和存档规则在服务端与共享包的测试里。
use crate::{world, World};
use mw_net_glue::Stepper;
use mw_player::{FrameInput, MoveInput};
use mw_world::{BlockPos, AIR};

/// 一帧里把准星转到相对出生点的一点上，同时带着 `input` 里的按键。
fn turn(b: &mut Stepper, rel: [f32; 3], mut input: FrameInput) {
    let o = b.at(0, 0, 0);
    let origin = glam::Vec3::new(o.x as f32, o.y as f32, o.z as f32);
    let player = b.game.player();
    let to = origin + glam::Vec3::from_array(rel) - player.camera().eye.as_vec3();
    let yaw = to.x.atan2(-to.z);
    let pitch = to.y.atan2(to.x.hypot(to.z));
    let tau = std::f32::consts::TAU;
    let dyaw = (yaw - player.look.yaw + tau / 2.).rem_euclid(tau) - tau / 2.;
    input.mouse_delta = glam::Vec2::new(dyaw, player.look.pitch - pitch) / player.cfg.sensitivity;
    b.frame(input);
}

/// `rel` 那格顶面中央。
fn top(rel: [i32; 3]) -> [f32; 3] {
    [
        rel[0] as f32 + 0.5,
        rel[1] as f32 + 0.95,
        rel[2] as f32 + 0.5,
    ]
}

fn is(b: &Stepper, rel: [i32; 3], name: &str) -> bool {
    let id = match name {
        "base:air" => AIR,
        _ => b.block_id(name),
    };
    b.game.block(b.at(rel[0], rel[1], rel[2])) == Some(id)
}

/// 右键一次，等相对出生点的那格变成 `name`。
fn click_until(b: &mut Stepper, rel: [i32; 3], name: &str) {
    b.click().unwrap();
    b.until(name, |b| is(b, rel, name)).unwrap();
}

#[test]
fn holding_use_tills_each_cell_swept_and_sneaking_tills_a_square() {
    let World { bench: mut b, .. } = world(2026);
    for x in 1..=3 {
        for z in -2..=2 {
            b.set([x, -1, z], "base:dirt").unwrap();
        }
    }
    b.hold("wooden_hoe", 1).unwrap();
    let (first, second) = ([2, -1, -2], [2, -1, -1]);
    let held = FrameInput {
        use_held: true,
        ..Default::default()
    };
    let press = FrameInput {
        use_pressed: true,
        ..held
    };
    b.aim(top(first));
    b.frame(press);
    b.until("第一格", |b| is(b, first, "base:farmland"))
        .unwrap();
    b.sync(b.at(0, 0, 0)).unwrap();
    assert!(is(&b, second, "base:dirt"), "没扫到的格不动");
    turn(&mut b, top(second), held);
    b.until("扫过的下一格", |b| is(b, second, "base:farmland"))
        .unwrap();

    b.frame(FrameInput::default());
    b.aim(top([2, -1, 1]));
    let sneaking = FrameInput {
        movement: MoveInput {
            sneak: true,
            ..Default::default()
        },
        ..press
    };
    turn(&mut b, top([2, -1, 1]), sneaking);
    for x in 1..=3 {
        for z in 0..=2 {
            b.until("潜行 3×3", |b| is(b, [x, -1, z], "base:farmland"))
                .unwrap();
        }
    }
}

#[test]
fn a_carrot_is_planted_on_tilled_soil() {
    let World { bench: mut b, .. } = world(2026);
    b.set([2, -1, 0], "base:dirt").unwrap();
    b.hold("wooden_hoe", 1).unwrap();
    b.aim(top([2, -1, 0]));
    click_until(&mut b, [2, -1, 0], "base:farmland");
    b.hold("seed_carrot", 4).unwrap();
    b.aim(top([2, -1, 0]));
    click_until(&mut b, [2, 0, 0], "base:crop_carrot_s1");
    b.until("扣一粒种子", |b| b.count("seed_carrot") == 3)
        .unwrap();
}

#[test]
fn a_crop_stick_goes_up_on_farmland() {
    let World { bench: mut b, .. } = world(2026);
    b.set([2, -1, 0], "base:farmland").unwrap();
    b.hold("crop_stick", 2).unwrap();
    b.aim(top([2, -1, 0]));
    click_until(&mut b, [2, 0, 0], "base:crop_stick_double");
    b.until("扣一根架子", |b| b.count("crop_stick") == 1)
        .unwrap();
}

/// 把植物种在脚边泥土上并对准它实际形状的中心。
fn plant_and_aim(b: &mut Stepper, name: &str) {
    let rel = [2, 0, 0];
    b.set([2, -1, 0], "base:dirt").unwrap();
    b.set(rel, name).unwrap();
    let p: BlockPos = b.at(rel[0], rel[1], rel[2]);
    let (min, max) = b.game.outline_groups([p.x, p.y, p.z])[0][0];
    let mid = |i: usize| rel[i] as f32 + (min[i] + max[i]) / 2.;
    b.aim([mid(0), mid(1), mid(2)]);
}

#[test]
fn berries_are_picked_and_fiber_grass_is_cut_then_dug_up() {
    let World { bench: mut b, .. } = world(2026);
    plant_and_aim(&mut b, "base:wild_berry_bush");
    click_until(&mut b, [2, 0, 0], "base:wild_berry_bush_picked");

    b.set([2, 0, 0], "base:air").unwrap();
    plant_and_aim(&mut b, "base:wild_fiber_grass");
    click_until(&mut b, [2, 0, 0], "base:wild_fiber_grass_cut");
    b.hold("tool_transplant_spade", 1).unwrap();
    plant_and_aim(&mut b, "base:wild_fiber_grass_cut");
    click_until(&mut b, [2, 0, 0], "base:air");

    b.hold("tool_scraper", 1).unwrap();
    plant_and_aim(&mut b, "base:log_resin");
    b.click().unwrap();
    b.sync(b.at(2, 0, 0)).unwrap();
    assert!(is(&b, [2, 0, 0], "base:log_resin"), "刮胶不伤树干");
}
