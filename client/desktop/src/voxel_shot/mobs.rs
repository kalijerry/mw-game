//! `MW_DEMO=mobs`：在面前的平地上摆生物，给造型出对比图和动作片。
//!
//! `MW_MOBS="种类@右移,前距[,转角[,离地]];…"`，种类省略 `base:` 前缀，转角是度，0 为正对镜头。
//! 守卫写成 `sanctum_warden:动作:秒数:盾`，炽隙守卫写成 `rift_sentinel:动作:秒数`，后几项可省。
//! 设了 `MW_MOB_FILM=目录` 就按 `MW_FILM` 给的动作表逐帧拍片。

use glam::Vec3;
use mw_graphics::Renderer;
use mw_play::VoxelGame;
use mw_scene::voxel::actor_mesh;
use mw_scene::voxel::actors::ActorRenderInstance;
use mw_scene::voxel::sentinel::{sentinel_mesh, SentinelAction, SentinelDraw, SentinelPose};
use mw_scene::voxel::warden::{warden_mesh, WardenAction, WardenDraw, WardenPose};
use mw_scene::voxel::ChunkMesh;
use mw_world::{BlockPos, BlockRegistry};

/// 片子的帧率。
const FPS: f32 = 15.;

/// 铺一块和首领场地一样的暗砖地。
pub(super) fn stage(game: &mut VoxelGame) {
    super::figures::stage(game);
    let at = mw_player::cell_at(game.player().body.pos);
    let Some(brick) = game.registry().lookup("base:sanctum_brick") else {
        return;
    };
    for x in -18..=18 {
        for z in -18..=18 {
            game.set_block(BlockPos::new(at.x + x, at.y - 1, at.z + z), brick);
        }
    }
}

/// 半宽与身高，米；须与各种类登记的碰撞规格一致。
fn size(kind: &str) -> (f32, f32) {
    match kind {
        "fauna_work_hound" => (0.4, 1.1),
        "animal_dairy" | "mount" => (0.45, 1.4),
        "animal_fowl" => (0.25, 0.6),
        "animal_fleece" => (0.35, 1.05),
        "wandering_trader" => (0.3, 1.75),
        "pack_beast" => (0.42, 1.6),
        _ => (0.35, 1.8),
    }
}

/// 名单里的一项。
struct Item {
    kind: String,
    at: glam::DVec3,
    yaw: f32,
}

fn items(game: &VoxelGame) -> Result<Vec<Item>, String> {
    let spec = std::env::var("MW_MOBS").map_err(|_| "MW_DEMO=mobs 要配 MW_MOBS".to_owned())?;
    let me = game.player();
    let front = (me.look.direction() * Vec3::new(1., 0., 1.)).normalize_or_zero();
    let right = front.cross(Vec3::Y);
    let toward = (-front.x).atan2(-front.z);
    spec.split(';')
        .filter(|item| !item.is_empty())
        .map(|item| {
            let bad = || format!("MW_MOBS 读不懂：{item}");
            let (kind, place) = item.split_once('@').ok_or_else(bad)?;
            let n: Vec<f32> = place
                .split(',')
                .map(|v| v.trim().parse().map_err(|_| bad()))
                .collect::<Result<_, _>>()?;
            let (&dx, &dz) = n.first().zip(n.get(1)).ok_or_else(bad)?;
            let mut at = me.body.pos + (front * dz + right * dx).as_dvec3();
            at.y = at.y.floor() + f64::from(n.get(3).copied().unwrap_or(0.));
            Ok(Item {
                kind: kind.to_owned(),
                at,
                yaw: toward + n.get(2).copied().unwrap_or(0.).to_radians(),
            })
        })
        .collect()
}

fn action(name: &str) -> Result<WardenAction, String> {
    Ok(match name {
        "hover" => WardenAction::Hover,
        "attack" => WardenAction::Attack,
        "swipe" => WardenAction::Swipe,
        "land" => WardenAction::Land,
        "ground" => WardenAction::Ground,
        "takeoff" => WardenAction::Takeoff,
        "hurt" => WardenAction::Hurt,
        "die" => WardenAction::Die,
        _ => return Err(format!("没有这个动作：{name}")),
    })
}

/// 片子里守卫离地几格：游戏里这由服务端挪位置。
fn height(act: WardenAction, t: f32) -> f64 {
    const UP: f64 = 2.5;
    let ease = |from: f32, span: f32| {
        let p = f64::from(((t - from) / span).clamp(0., 1.));
        p * p * (3. - 2. * p)
    };
    match act {
        WardenAction::Hover | WardenAction::Attack => UP,
        WardenAction::Land => UP * (1. - ease(0., 1.4)),
        WardenAction::Takeoff => UP * ease(0.45, 1.0),
        _ => 0.,
    }
}

/// 名单里的守卫造型；`over` 给定时顶替各项自带的姿势和离地高度。
fn wardens(
    game: &VoxelGame,
    items: &[Item],
    over: Option<(WardenPose, f64)>,
) -> Result<Vec<WardenDraw>, String> {
    let tiles = game.warden_tiles().ok_or("材质包缺守卫贴图")?;
    let mut out = Vec::new();
    for item in items {
        let mut parts = item.kind.split(':');
        if parts.next() != Some("sanctum_warden") {
            continue;
        }
        let act = action(parts.next().unwrap_or("ground"))?;
        let time = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0.);
        let shield = parts.next() == Some("shield");
        out.push(WardenDraw {
            feet: (item.at + glam::DVec3::Y * over.map_or(0., |o| o.1)).to_array(),
            yaw: item.yaw,
            from: None,
            clock: over.map_or(time, |o| o.0.time),
            hurt: 0.,
            pose: over.map_or(
                WardenPose {
                    action: act,
                    time,
                    shield,
                },
                |o| o.0,
            ),
            tiles,
            light: [0, 255],
        });
    }
    Ok(out)
}

/// 名单里的炽隙守卫。
fn sentinels(game: &VoxelGame, items: &[Item], revision: u64) -> Result<Vec<ChunkMesh>, String> {
    let tiles = game.sentinel_tiles().ok_or("材质包缺炽隙守卫贴图")?;
    let mut out = Vec::new();
    for item in items {
        let mut parts = item.kind.split(':');
        if parts.next() != Some("rift_sentinel") {
            continue;
        }
        let action = match parts.next().unwrap_or("idle") {
            "idle" => SentinelAction::Idle,
            "walk" => SentinelAction::Walk,
            "attack" => SentinelAction::Attack,
            "die" => SentinelAction::Die,
            name => return Err(format!("没有这个动作：{name}")),
        };
        let time = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0.);
        let draw = SentinelDraw {
            feet: item.at.to_array(),
            yaw: item.yaw,
            pose: SentinelPose { action, time },
            stride: 1.3,
            hurt: 0.,
            tiles,
            light: [0, 255],
        };
        out.push(sentinel_mesh(&draw, revision));
    }
    Ok(out)
}

/// 按 `MW_MOBS` 摆出生物，画进 `gpu`。
pub(super) fn show(
    gpu: &mut Renderer,
    game: &VoxelGame,
    over: Option<(WardenPose, f64)>,
    revision: u64,
) -> Result<(), String> {
    let items = items(game)?;
    let actors: Vec<ActorRenderInstance> = items
        .iter()
        .enumerate()
        .filter(|(_, item)| {
            !item.kind.starts_with("sanctum_warden") && !item.kind.starts_with("rift_sentinel")
        })
        .map(|(i, item)| {
            let (half_width, height) = size(&item.kind);
            ActorRenderInstance {
                id: i as u64 + 1,
                kind_name: format!("base:{}", item.kind),
                pos: item.at.to_array(),
                yaw: item.yaw,
                tilt: [0.; 2],
                half_width,
                height,
            }
        })
        .collect();
    let mut meshes = actor_mesh::actor_meshes(&game.actor_draws(&actors), revision);
    for draw in wardens(game, &items, over)? {
        meshes = actor_mesh::merge_dynamic(meshes, vec![warden_mesh(&draw, revision)]);
    }
    for mesh in sentinels(game, &items, revision)? {
        meshes = actor_mesh::merge_dynamic(meshes, vec![mesh]);
    }
    let people = crate::moving::People {
        seen: Vec::new(),
        unseen: Some(game.own_person(false)),
        holding: Default::default(),
        off_holding: Default::default(),
        outfits: Default::default(),
    };
    crate::moving::Cast::preview().show(gpu, game, &people, 0., meshes);
    Ok(())
}

/// `MW_FILM="动作:秒数:盾;…"` 逐段拍片，每秒 [`FPS`] 帧，写成 `目录/0000.png`。
pub(super) fn film(
    gpu: &mut Renderer,
    game: &VoxelGame,
    dir: &std::path::Path,
    mut shoot: impl FnMut(&mut Renderer, &std::path::Path) -> Result<(), String>,
) -> Result<(), String> {
    let script = std::env::var("MW_FILM").map_err(|_| "缺 MW_FILM".to_owned())?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut frame = 0u32;
    for part in script.split(';').filter(|p| !p.is_empty()) {
        let mut f = part.split(':');
        let act = action(f.next().unwrap_or_default())?;
        let seconds: f32 = f.next().and_then(|v| v.parse().ok()).ok_or("片段缺秒数")?;
        let shield = f.next() == Some("shield");
        for i in 0..(seconds * FPS) as u32 {
            let pose = WardenPose {
                action: act,
                time: i as f32 / FPS,
                shield,
            };
            show(
                gpu,
                game,
                Some((pose, height(act, pose.time))),
                u64::from(frame) + 2,
            )?;
            shoot(gpu, &dir.join(format!("{frame:04}.png")))?;
            frame += 1;
        }
    }
    Ok(())
}
