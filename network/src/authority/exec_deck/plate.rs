//! 载具钢板上的两件事：整形锤敲平和补焊枪补焊，以及管理指令 `/shell` 打一发穿甲弹。
//!
//! 装甲规则和损伤状态都在 `mw-fleet`；这里只认手里的工具、算视线和排炮弹。

use crate::authority::srv_cmd::{ServerCommandOutcome, ServerCommandReceipt};
use crate::authority::state::AuthorityState;
use anyhow::{bail, ensure, Context, Result};
use mw_actions::reach::{block_reach, check_reach};
use mw_coord::Coord;
use mw_fleet::{FieldWork, ShellImpact, ShellKind, HULL_PLATES};
use mw_mod_player::PlayerRead;
use mw_motion::Pose;
use mw_session::PlayerId;
use mw_space_store::SpaceKey;
use mw_world::{BlockPos, BlockRegistry, AIR};

/// `/shell` 打得到的最远距离。
const RANGE: f64 = 96.0;
/// 默认威力，约一发小口径穿甲弹。
pub(in crate::authority) const SHELL_POWER: u8 = 4;

/// 手里的东西对钢板做什么；不是这两样工具返回 `None`。
pub(super) fn tool_in_hand(st: &AuthorityState, player: PlayerId) -> Option<FieldWork> {
    let snap = st.players.snap_pose(player, st.player_pose(player));
    let held = snap.core(player.0)?.active().held()?;
    match snap.registry().get(held.item).key.as_str() {
        "hull_hammer" => Some(FieldWork::Hammer),
        "welding_torch" => Some(FieldWork::Weld),
        _ => None,
    }
}

/// 在载具的 `at` 那块钢板上干活。点的不是钢板返回 `None`，照平常的使用处理。
pub(super) fn work(
    st: &mut AuthorityState,
    key: SpaceKey,
    at: [Coord; 3],
    feet: [f32; 3],
    work: FieldWork,
) -> Option<Result<()>> {
    let cell = BlockPos::new(at[0], at[1], at[2]);
    let block = st.decks.craft(key)?.1.get(cell);
    let blocks = st.deck_blocks().ok()?;
    let plate = blocks
        .def(block)
        .is_some_and(|d| HULL_PLATES.contains(&d.name.as_str()));
    plate.then(|| mend(st, key, cell, feet, work))
}

fn mend(
    st: &mut AuthorityState,
    key: SpaceKey,
    cell: BlockPos,
    feet: [f32; 3],
    work: FieldWork,
) -> Result<()> {
    let eye = [feet[0], feet[1] + 1.62, feet[2]];
    let pos = [cell.x, cell.y, cell.z];
    check_reach(eye, pos, block_reach() + 1.0).map_err(|_| anyhow::anyhow!("太远了"))?;
    let (yard, _) = st.decks.parts().context("fleet missing")?;
    if yard.fleet.field_work(key, cell, work) == 0 {
        bail!(match work {
            FieldWork::Hammer => "这块板没有凹痕",
            FieldWork::Weld => "这块板没有裂缝",
        });
    }
    Ok(())
}

/// 从玩家眼睛沿视线打一发穿甲弹，打中最近的那辆载具。
pub(in crate::authority) fn run_shell(
    st: &mut AuthorityState,
    player: PlayerId,
    power: u8,
) -> Result<ServerCommandReceipt> {
    let pose = st.player_pose(player).context("player position unknown")?;
    let posture = mw_player::Posture::of(pose.crouching, pose.prone);
    let mut eye = pose.feet;
    eye[1] += f64::from(posture.eye_height());
    let (yaw, pitch) = (f64::from(pose.yaw), f64::from(pose.pitch));
    let dir = [
        yaw.sin() * pitch.cos(),
        pitch.sin(),
        -yaw.cos() * pitch.cos(),
    ];
    st.dim.decks.ready(&st.catalog.block_names)?;
    let (yard, spaces) = st.decks.parts().context("fleet missing")?;
    let nearest = yard
        .fleet
        .keys()
        .filter_map(|key| {
            let (pose, space) = (yard.fleet.pose(key)?, spaces.get(key)?);
            let (from, way, far) = aim(&pose, eye, dir, |p| space.get(p) != AIR)?;
            Some((far, key, from, way))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let (_, key, from, way) = nearest.context("视线上没有载具")?;
    let force = f32::from(power);
    let hit = ShellImpact {
        kind: ShellKind::Ap,
        ray_origin: from.map(|v| v as f32),
        ray_dir: way.map(|v| v as f32),
        impulse_mag: force * 6.0,
        penetration: force * 0.5,
        blast_radius: 0.0,
        contact_duration_s: 0.01,
    };
    ensure!(yard.fleet.shell(key, hit), "这辆载具没有钢板");
    Ok(ServerCommandReceipt {
        outcome: ServerCommandOutcome::Applied,
        revision: 0,
        chunk: None,
        message: "炮弹已打出".into(),
    })
}

/// 视线换到载具自己的格子里，返回起点、方向和到第一个实心格的距离。
fn aim(
    pose: &Pose,
    eye: [f64; 3],
    dir: [f64; 3],
    solid: impl Fn(BlockPos) -> bool,
) -> Option<([f64; 3], [f64; 3], f64)> {
    let (from, way) = (pose.point_in(eye), pose.way_in(dir));
    let step = 0.1;
    (0..(RANGE / step) as u32)
        .map(|i| f64::from(i) * step)
        .find(|far| {
            let c: [Coord; 3] =
                std::array::from_fn(|i| (from[i] + way[i] * far).floor() as Coord);
            solid(BlockPos::new(c[0], c[1], c[2]))
        })
        .map(|far| (from, way, far))
}
