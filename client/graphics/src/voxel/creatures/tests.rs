//! 合批的生物和逐顶点拼的模型是同一个样子：着色器在显卡上算出每个顶点，逐个和
//! [`actor_meshes`] 的结果比。没有能离屏渲染的设备时自动跳过。
mod probe;

use super::*;
use crate::Renderer;
use mw_scene::voxel::actor_anim::ActorAnim;
use mw_scene::voxel::actor_mesh::{actor_meshes, ActorDraw};
use mw_scene::voxel::actor_tip::Tip;
use mw_scene::voxel::actors::ActorRenderInstance;
use mw_scene::voxel::creature::{CreatureBook, CreatureSkin, Species};
use mw_scene::voxel::vertex::{pack as pack_vertices, turned_direction, ChunkVertex, NORMALS};
use std::f32::consts::PI;

const BOOK: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/packs/default/models/creatures.json"
));
/// 位置最多差多少，格。最高的种类有四格多高，显卡三角函数的误差乘上去还在里面。
const CLOSE: f32 = 2e-3;
/// 镜头远在世界另一头时，位置照样按渲染原点算。
const FAR: i64 = 99_999_989_760;

/// 每一种造型：内置的、材质包里改过的，和全部野生动物。
fn everyone() -> Vec<CreatureSkin> {
    let (book, _) = CreatureBook::parse(BOOK);
    let skin = |species, model| CreatureSkin {
        species,
        tiles: [1, 2, 3, 4, 5, 6],
        down: false,
        model,
    };
    let wild = (0..).map(Species::Wild);
    let wild = wild.map_while(|s| Some(skin(s, Some(book.get(s)?))));
    let plain = Species::ALL.map(|s| skin(s, None));
    let redrawn = Species::ALL.map(|s| skin(s, book.get(s)));
    plain.into_iter().chain(redrawn).chain(wild).collect()
}

/// 站着、走着、扭头、趴下、挨打、前扑、倒地下沉、站在歪的甲板上，朝向和远近各不相同。
fn poses(skin: &CreatureSkin) -> Vec<ActorDraw> {
    let walk = |leg, yaw, clock| ActorAnim {
        leg,
        arm: leg * 0.35,
        head_yaw: 0.8 * f32::signum(leg),
        head_pitch: -0.4,
        yaw: Some(yaw),
        clock,
        ..ActorAnim::default()
    };
    let still = ActorAnim::default();
    let up = Tip::default();
    let fall = Tip {
        lean: 0.2,
        roll: 1.4,
        sink: 0.3,
        shrink: 0.5,
    };
    let lunge = Tip { lean: 0.35, ..up };
    let far = FAR as f64;
    let cases = [
        (still, up, [0.; 2], false, 0., [3.5, 64., 7.25]),
        (walk(0.61, 0.7, 3.), up, [0.; 2], false, 0.3, [-9.5, 3., 2.]),
        (
            walk(-0.5, -2.4, 9e4),
            up,
            [0.; 2],
            false,
            0.,
            [17., 70.5, -40.],
        ),
        (walk(0.3, 1.9, 5.), up, [0.; 2], true, 1., [0.; 3]),
        (
            walk(0.02, 3.1, 8.),
            lunge,
            [0.; 2],
            false,
            0.6,
            [1., 2., 3.],
        ),
        (
            walk(0.4, 5.5, 2.),
            fall,
            [0.; 2],
            false,
            0.9,
            [30., 60., 30.],
        ),
        (
            walk(0.6, 0.9, 1.),
            fall,
            [0.5, -0.8],
            false,
            0.,
            [5., 9., 5.],
        ),
        (
            walk(0.6, 0.9, 1.),
            up,
            [far.sin() as f32, 0.4],
            false,
            0.,
            [far + 3.25, 64., 7.75 - far],
        ),
    ];
    let mut id = 0;
    let made = cases.map(|(anim, tip, tilt, down, hurt, pos)| {
        id += 1;
        ActorDraw {
            actor: ActorRenderInstance {
                id,
                kind_name: "base:fauna_test".into(),
                pos,
                yaw: 1.1,
                tilt,
                half_width: 0.5,
                height: 1.,
            },
            tile: 0,
            eye_tile: 0,
            skin: None,
            creature: Some(CreatureSkin {
                down,
                ..skin.clone()
            }),
            arrow: None,
            tip,
            anim,
            block_light: 40,
            sky_light: 200,
            hurt,
        }
    });
    made.into()
}

fn direction(code: u8) -> glam::Vec3 {
    let axis = NORMALS.get(usize::from(code));
    axis.map_or_else(
        || turned_direction(code),
        |n| glam::IVec3::from(*n).as_vec3(),
    )
}

#[test]
fn the_shader_poses_every_species_like_the_plain_meshes() {
    let Ok(r) = Renderer::offscreen([16, 16], false) else {
        return;
    };
    let pipeline = probe::pipeline(&r);
    let (mut farthest, mut steps, mut all) = (0_f32, 0, 0);
    for skin in everyone() {
        let (mut herd, mut frame) = (Herd::default(), CreatureFrame::default());
        let draws = poses(&skin);
        assert!(
            herd.pose(&draws, None, &[], 1, &mut frame).is_empty(),
            "都能合批"
        );
        let [shape] = herd.shapes() else {
            panic!("一种造型只建一份")
        };
        let mut joints = Vec::new();
        shape
            .joints
            .iter()
            .for_each(|j| joints.extend(j.to_bytes()));
        // 每只各按自己附近的原点算，世界尽头的那只也一样准。
        let origins = draws.iter().map(|d| {
            let [x, _, z] = d.actor.pos.map(|v| (v / 4096.).round() as i64 * 4096);
            [x, z]
        });
        let origins: Vec<_> = origins.collect();
        let each = frame.instances.iter().zip(&origins);
        let instances: Vec<u8> = each.flat_map(|(one, &o)| one.to_bytes(o)).collect();
        let count = shape.mesh.vertices.len();
        let vertices = pack_vertices(&shape.mesh.vertices);
        let got = probe::on_gpu(
            &r,
            &pipeline,
            [&vertices, &joints, &instances],
            count * draws.len(),
        );
        for (k, (draw, [x, z])) in draws.iter().zip(origins).enumerate() {
            let want = actor_meshes([draw], 1).remove(0);
            assert_eq!(want.opaque.indices, shape.mesh.indices);
            let origin = [want.key[0] * 16 - x, want.key[1] * 16, want.key[2] * 16 - z];
            let origin = glam::Vec3::from(origin.map(|v| v as f32));
            for (i, v) in want.opaque.vertices.iter().enumerate() {
                let words = &got[(k * count + i) * 8..][..5];
                let bytes: [u8; 20] = bytemuck::cast_slice(words).try_into().unwrap();
                let g = ChunkVertex::from_bytes(&bytes);
                let who = format!("{:?} 第 {k} 种姿势第 {i} 个顶点：{g:?} {v:?}", skin.species);
                let off = glam::Vec3::from(g.pos).distance(origin + glam::Vec3::from(v.pos));
                farthest = farthest.max(off);
                assert!(off < CLOSE, "{who} 差 {off}");
                let same = |v: &ChunkVertex| {
                    let light = [v.block_light, v.sky_light];
                    (v.u, v.v, v.tile, light, v.ao, v.flags)
                };
                assert_eq!(same(&g), same(v), "{who}");
                all += 1;
                if g.normal != v.normal {
                    // 正好落在两档分界上的面，两边零头不同会差一档，再多就是算错了。
                    let turned = direction(g.normal).angle_between(direction(v.normal));
                    assert!(turned < PI / 8. + 0.01, "{who} 法线差 {turned}");
                    steps += 1;
                }
            }
        }
    }
    println!("{all} 个顶点，位置最多差 {farthest} 格，{steps} 个法线差一档");
}

fn standing(id: u64, x: f64) -> CreatureInstance {
    let skin = everyone().remove(0);
    let mut draw = poses(&skin).remove(0);
    (draw.actor.id, draw.actor.pos[0]) = (id, x);
    let (mut herd, mut frame) = (Herd::default(), CreatureFrame::default());
    herd.pose(&[draw], None, &[], 1, &mut frame);
    frame.instances[0]
}

#[test]
fn the_pose_before_follows_the_same_creature_when_others_come_and_go() {
    let was = [standing(1, 1.), standing(2, 2.), standing(3, 3.)];
    let now = [standing(2, 20.), standing(9, 90.), standing(3, 30.)];
    let found: Vec<_> = before(&now, &was).map(|c| (c.id, c.feet[0])).collect();
    assert_eq!(found, [(2, 2.), (9, 90.), (3, 3.)]);
}

#[test]
fn parallel_write_was_matches_before_and_ring_wrap_invalidates_prev_slot() {
    let origin = [0, 0];
    let was: Vec<_> = (0..1200u64).map(|i| standing(i, i as f64)).collect();
    let mut now = Vec::with_capacity(1200);
    for i in (0..1200u64).rev() {
        let id = if i % 10 == 0 { 5000 + i } else { i };
        now.push(standing(id, (i + 1000) as f64));
    }
    let want: Vec<u8> = before(&now, &was)
        .flat_map(|c| c.to_bytes(origin))
        .collect();
    let mut places = upload::IdMap::default();
    let mut got = Vec::new();
    upload::write_was(&now, &was, origin, &mut places, &mut got);
    assert_eq!(got, want);

    let Ok(mut r) = Renderer::offscreen([16, 16], false) else {
        return;
    };
    let tiles = crate::voxel::textures::TileSet::placeholder(9);
    let pack = crate::voxel::pack::ShaderPack::builtin_for(crate::voxel::pack::Tier::Low);
    r.enable_voxels(&tiles, &pack).expect("enable voxels");
    let skin = everyone().remove(0);
    let draw = poses(&skin).remove(0);
    let (mut herd, mut frame) = (Herd::default(), CreatureFrame::default());
    herd.pose(&[draw], None, &[], 1, &mut frame);
    let (v, device) = r.voxels().expect("voxels");
    v.set_creatures(device, &herd, &frame);
    let first = v.creatures.ring.current();
    assert_eq!(v.creatures.use_prev_now, Some(first));
    v.creatures.finish_frame();
    // 之后不调用 finish_frame 连续提交 3 次，直到环形缓冲绕回 first 槽位。
    for _ in 0..RING_SLOTS {
        v.set_creatures(device, &herd, &frame);
    }
    assert_eq!(v.creatures.ring.current(), first);
    assert_eq!(v.creatures.prev_now_slot, None);
    assert_eq!(v.creatures.use_prev_now, None);
}
