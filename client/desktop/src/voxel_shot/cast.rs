//! 看灯影里会动的东西用：`MW_LAMP_CAST=1` 在机位前方站几只生物，放一台绕竖轴转的部件。
//! 配 `MW_MIRROR=lamps` 的暗屋用。`MW_LAMP_CAST=empty` 只清场，`MW_LAMP_GONE=1.5` 连拍到这一秒时撤走，看有没有残影；
//! `MW_LAMP_MOVERS=0` 关掉灯影里的动态物，`MW_PASSES=1` 连拍时打印上一帧灯影段的显卡耗时（毫秒）和更新面数。

use glam::{Affine3A, DVec3, Vec3};
use mw_graphics::caps::{Item, Level};
use mw_graphics::Renderer;
use mw_play::{VistaView, VoxelGame};
use mw_scene::voxel::actors::ActorRenderInstance;
use mw_scene::voxel::creature::herd::{CreatureFrame, Herd};
use mw_scene::voxel::drops::{drop_meshes, DropInstance, DropShape};
use mw_scene::voxel::parts::{PartFrame, PartInstance, PartRun};
use std::env;

/// 种类、往前、往右几格。
const STAND: [(&str, f32, f32); 3] = [
    ("fauna_wolf", 3.5, -1.5),
    ("fauna_goose", 4.5, 1.),
    ("fauna_tiger", 8., -1.),
];
/// 转臂的位置和半边长。
const ARM: (f32, f32, f32) = (3.5, 0.8, 1.6);
const HALF: [f32; 3] = [1.1, 0.1, 0.25];

/// 在宿主交完这一帧的动态内容之后调用，`t` 是秒。
pub(super) fn show(gpu: &mut Renderer, game: &VoxelGame, at: &VistaView, t: f32) {
    if env::var_os("MW_PASSES").is_some() {
        let lamps = gpu.gpu_passes().iter().find(|p| p.name == "lamps");
        if let Some(ms) = lamps.map(|p| p.ms) {
            let faces = gpu.voxels().map_or(0, |(v, _)| v.lamp_mover_faces());
            eprintln!("LAMPS {t:.2} {ms:.3} {faces}");
        }
    }
    if env::var("MW_LAMP_MOVERS").as_deref() == Ok("0") {
        let request = gpu.quality_request();
        gpu.set_quality_request(Some(request.with(Item::ActorShadows, Level::Off)));
    }
    let Some((voxels, device)) = gpu.voxels() else {
        return;
    };
    let Ok(cast) = env::var("MW_LAMP_CAST") else {
        return;
    };
    let feet = mw_player::cell_at(Vec3::from(at.eye).as_dvec3());
    // 脚下那一层的顶面，和暗屋的地面对齐。
    let floor = DVec3::new(feet.x as f64 + 0.5, feet.y as f64 - 1., feet.z as f64 + 0.5);
    let look = mw_player::Look {
        yaw: at.yaw.to_radians(),
        pitch: 0.,
    };
    let ahead = look.direction();
    let right = ahead.cross(Vec3::Y);
    let place = |f: f32, s: f32| floor + (ahead * f + right * s).as_dvec3();
    let gone = env::var("MW_LAMP_GONE").ok().and_then(|v| v.parse().ok());
    if cast == "empty" || gone.is_some_and(|gone: f32| t >= gone) {
        voxels.clear_creatures();
        voxels.set_parts(device, &PartFrame::default());
        return;
    }
    let actors: Vec<ActorRenderInstance> = STAND
        .iter()
        .enumerate()
        .map(|(i, &(kind, f, s))| ActorRenderInstance {
            id: i as u64 + 1,
            kind_name: format!("base:{kind}"),
            pos: place(f, s).to_array(),
            yaw: (-ahead.x).atan2(-ahead.z) + 0.8 * s,
            tilt: [0.; 2],
            half_width: 0.5,
            height: 1.,
        })
        .collect();
    let draws = game.actor_draws(&actors);
    let (mut herd, mut frame) = (Herd::default(), CreatureFrame::default());
    herd.pose(&draws, None, &[at.eye.map(f64::from)], 1, &mut frame);
    voxels.set_creatures(device, &herd, &frame);

    let shape = DropShape::Cube {
        tiles: match game.held_shape_of("base:planks") {
            DropShape::Cube { tiles } => tiles,
            _ => [1; 6],
        },
    };
    let mesh = drop_meshes(
        &[DropInstance {
            pos: [8.; 3],
            yaw: 0.,
            copies: 1,
            block_light: 0,
            sky_light: 0,
            lift: 0.,
            shape,
        }],
        1,
    );
    let mut arm = mesh[0].opaque.clone();
    let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    for v in &arm.vertices {
        low = low.min(v.pos.into());
        high = high.max(v.pos.into());
    }
    for v in &mut arm.vertices {
        let unit = (Vec3::from(v.pos) - (low + high) * 0.5) / ((high - low) * 0.5);
        v.pos = (unit * Vec3::from(HALF)).to_array();
    }
    voxels.set_part_shapes(device, &[arm]);
    let (f, up, s) = ARM;
    let to = place(f, s) + DVec3::Y * f64::from(up);
    let turn = Affine3A::from_rotation_y(0.6 + t * 1.8).matrix3;
    let rows = std::array::from_fn(|k| {
        let row = turn.row(k);
        [row.x, row.y, row.z, 0.].map(f64::from)
    });
    let mut one = PartInstance {
        rows,
        light: [150, 0],
    };
    for (k, row) in one.rows.iter_mut().enumerate() {
        row[3] = to[k];
    }
    voxels.set_parts(
        device,
        &PartFrame {
            instances: vec![one],
            runs: vec![PartRun {
                shape: 0,
                first: 0,
                hidden: 0,
                casts: 1,
                count: 1,
            }],
            order: 1,
        },
    );
}
