//! 无窗口验证玩家形象。`MW_DEMO=players`：面前两个别的玩家，看朝向、俯仰与姓名位置。
//! `MW_DEMO=figures`：面前一排人分别站、转身、走、跑、蹲、跳、拿着东西挖，看造型与动作。

use glam::Vec3;
use mw_graphics::players::Avatar;
use mw_graphics::Renderer;
use mw_play::VoxelGame;
use mw_scene::voxel::figure::Person;
use mw_world::{BlockPos, BlockRegistry, Coord, AIR};
use std::f32::consts::{FRAC_PI_2, PI};

/// 走多少步让动作稳定下来。
const STEPS: u32 = 90;
const STEP: f32 = 1. / 60.;

pub(super) fn pair(game: &VoxelGame, forward: Vec3) -> (Vec<Person>, Vec<Avatar<'static>>) {
    let front = (forward * Vec3::new(1., 0., 1.)).normalize_or_zero();
    [(1, -0.85, "Hill"), (2, 0.85, "Fern")]
        .into_iter()
        .map(|(id, dx, name)| {
            let feet = game.player().body.pos.as_vec3() + front * 3.6 + front.cross(Vec3::Y) * dx;
            let yaw = game.player().look.yaw + PI + dx * 0.65;
            let person = Person {
                pitch: dx * 0.18,
                ..Person::standing(id, feet, yaw)
            };
            let name = Avatar {
                feet: feet.into(),
                turn: Default::default(),
                label: Some(name),
            };
            (person, name)
        })
        .unzip()
}

/// 在面前铺一块平地、清掉上面的东西，好看清脚和影子。
pub(super) fn stage(game: &mut VoxelGame) {
    let at = mw_player::cell_at(game.player().body.pos);
    let floor = game.registry().lookup("base:stone");
    let air = Some(AIR);
    for x in -18..=18 {
        for z in -18..=18 {
            for y in -4..8 {
                let p = BlockPos::new(at.x + x, at.y + y, at.z + z);
                if let Some(id) = if y < 0 { floor } else { air } {
                    game.set_block(p, id);
                }
            }
        }
    }
}

/// `at` 处脚下第一块实心方块的顶面。
fn ground(game: &VoxelGame, at: glam::DVec3) -> f64 {
    let top = at.y.floor() as Coord + 3;
    let solid = |y: &Coord| {
        let p = BlockPos::new(at.x.floor() as Coord, *y, at.z.floor() as Coord);
        let def = game.block(p).and_then(|id| game.registry().def(id));
        def.is_some_and(|d| d.solid)
    };
    (top - 12..top)
        .rev()
        .find(solid)
        .map_or(at.y, |y| y as f64 + 1.)
}

/// 一排摆姿势的人，动作走到稳定后画进 `gpu`。
pub(super) fn lineup(gpu: &mut Renderer, game: &VoxelGame) {
    let me = game.player();
    let front = (me.look.direction() * Vec3::new(1., 0., 1.)).normalize_or_zero();
    let right = front.cross(Vec3::Y);
    let to_me = me.look.yaw + PI;
    let held = Some(game.held_shape_of("base:iron_pick"));
    // 横向位置、朝向、走的速度、要改的状态。
    type Set = fn(&mut Person);
    let cast: [(f32, f32, f32, Set); 7] = [
        (-3.3, to_me, 0., |_| {}),
        (-2.2, to_me + PI, 0., |_| {}),
        (-1.1, to_me + FRAC_PI_2, 4.3, |_| {}),
        (0., to_me + FRAC_PI_2, 6.5, |_| {}),
        (1.1, to_me - 0.5, 0., |p| p.crouching = true),
        (2.2, to_me + 0.3, 0., |p| p.grounded = Some(false)),
        (3.3, to_me - 0.6, 0., |p| p.acting = true),
    ];
    let mut walking = crate::moving::Cast::preview();
    for step in 0..=STEPS {
        let left = (STEPS - step) as f32 * STEP;
        let seen = cast
            .iter()
            .enumerate()
            .map(|(i, &(dx, yaw, speed, set))| {
                let mut at = me.body.pos + (front * 5.6 + right * dx).as_dvec3();
                at.y = ground(game, at);
                let way = Vec3::new(yaw.sin(), 0., -yaw.cos());
                let mut p =
                    Person::standing(i as u64 + 1, at - (way * speed * left).as_dvec3(), yaw);
                p.grounded = Some(true);
                set(&mut p);
                if p.grounded == Some(false) {
                    p.feet.y += 0.45;
                }
                p.held = if i == 6 { held } else { None };
                p
            })
            .collect();
        let people = crate::moving::People {
            seen,
            unseen: Some(game.own_person(false)),
            holding: [(7, "base:tool_pickaxe".into())].into(),
            off_holding: Default::default(),
            outfits: Default::default(),
        };
        if step == STEPS {
            walking.show(gpu, game, &people, STEP, Vec::new());
        } else {
            walking.preview_step(game, &people, STEP);
        }
    }
}

/// 在同一机位比较造型正面与背面。按固定步长推进到给定时刻，重复截图可复现。
pub(super) fn wardrobe(gpu: &mut Renderer, game: &VoxelGame, seconds: f32) {
    let me = game.player();
    let front = (me.look.direction() * Vec3::new(1., 0., 1.)).normalize_or_zero();
    let right = front.cross(Vec3::Y);
    let mut people = crate::moving::People::default();
    for (id, dx, yaw) in [(1, -1.08, PI - 0.2), (2, 1.08, 0.25)] {
        let mut at = me.body.pos + (front * 2.9 + right * dx).as_dvec3();
        at.y = ground(game, at);
        let mut p = Person::standing(id, at, me.look.yaw + yaw);
        p.grounded = Some(true);
        people.seen.push(p);
    }
    let mut cast = crate::moving::Cast::preview();
    let steps = (seconds.clamp(0., 10.) / STEP).round() as u32;
    if steps > 0 {
        cast.preview_step(game, &people, 0.);
        for _ in 1..steps {
            cast.preview_step(game, &people, STEP);
        }
    }
    cast.show(
        gpu,
        game,
        &people,
        if steps > 0 { STEP } else { 0. },
        Vec::new(),
    );
}
