//! 眼睛看不看得见一块方块：逐个试朝外的面，路上没有实心方块挡着才算。

use crate::bot::{Bot, DT};
use crate::sense::SIDES;
use glam::Vec2;
use glam::Vec3;
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_world::{coord, BlockId, BlockPos, BlockRegistry, Coord};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::f32::consts::{PI, TAU};

/// 看得清的最远距离，格。
const SIGHT: f32 = 72.0;
/// 每次最多核对几条视线。
const RAYS: usize = 120;
pub(crate) fn center(p: BlockPos) -> Vec3 {
    Vec3::new(p.x as f32 + 0.5, p.y as f32 + 0.5, p.z as f32 + 0.5)
}

pub(crate) fn note(
    seen: &mut BTreeMap<BlockId, BTreeSet<[Coord; 3]>>,
    game: &VoxelGame,
    p: BlockPos,
) {
    if let Some(b) = game.block(p) {
        seen.entry(b).or_default().insert([p.x, p.y, p.z]);
    }
}

/// 朝外的一面：邻格不是实心的方向。
pub(crate) fn open_side(game: &VoxelGame, p: BlockPos) -> Option<[i32; 3]> {
    SIDES.into_iter().find(|d| {
        game.block(p.offset(*d))
            .is_some_and(|b| !game.registry().is_solid(b))
    })
}

/// 从眼睛到这块的中心或某个朝外的面，视线没被别的东西挡住。
fn visible(game: &VoxelGame, eye: Vec3, p: BlockPos) -> bool {
    let mid = center(p);
    let far = eye.distance(mid);
    // 和地面齐平的露头只露顶面，对着中心看会先撞上前面的地面，所以逐个看朝外的面。
    far < SIGHT
        && SIDES.into_iter().any(|d| {
            let out = Vec3::new(d[0] as f32, d[1] as f32, d[2] as f32);
            let open = |b| !game.registry().is_solid(b);
            (eye - mid).dot(out) > 0.5
                && game.block(p.offset(d)).is_some_and(open)
                && clear_line(game, eye, mid + out * 0.49, p)
        })
}

fn clear_line(game: &VoxelGame, eye: Vec3, to: Vec3, p: BlockPos) -> bool {
    // 草和花挡不住人眼，只有实心方块才算挡。
    let reg = game.registry();
    let far = eye.distance(to);
    let dir = (to - eye) / far.max(1e-3);
    let mut last = [Coord::MIN; 3];
    (0..(far / 0.2) as u32).all(|i| {
        let q = (eye + dir * (i as f32 * 0.2)).to_array();
        let q = q.map(|v| v.floor() as Coord);
        if q == last || q == [p.x, p.y, p.z] {
            return true;
        }
        last = q;
        game.block(BlockPos::new(q[0], q[1], q[2]))
            .is_some_and(|b| !reg.is_solid(b))
    })
}

/// 核对一批视线，看见的挪进 `seen`。近处的区块每次都看，远处的轮着看。
pub(crate) fn sight(
    from: &mut HashMap<[Coord; 3], Vec<BlockPos>>,
    seen: &mut BTreeMap<BlockId, BTreeSet<[Coord; 3]>>,
    game: &VoxelGame,
    eye: Vec3,
    home: [Coord; 3],
    turn: i32,
) {
    let mut left = RAYS;
    let side = -4i32..=4;
    let all = side
        .clone()
        .flat_map(|x| (-2i32..=2).flat_map(move |y| (-4i32..=4).map(move |z| [x, y, z])));
    let near = |d: &[i32; 3]| d.iter().all(|v| v.abs() <= 1);
    let mine = |d: &[i32; 3]| {
        near(d) && (d[0] + d[1] + d[2] + turn).rem_euclid(3) == 0
            || !near(d) && (d[0] * 5 + d[1] * 3 + d[2] + turn).rem_euclid(16) == 0
    };
    for d in all.filter(mine) {
        let c = [
            home[0] + coord(d[0]),
            home[1] + coord(d[1]),
            home[2] + coord(d[2]),
        ];
        let Some(list) = from.get_mut(&c) else {
            continue;
        };
        // 从上次停下的地方接着看，轮着来。
        let n = list.len().min(left).min(24);
        left -= n;
        for p in list.split_off(list.len() - n) {
            match visible(game, eye, p) {
                true => note(seen, game, p),
                false => list.insert(0, p),
            }
        }
    }
}

/// 转头的最快速度，弧度每秒。
const TURN: f32 = 8.0;

impl Bot {
    /// 朝 `at` 转一帧要用的鼠标位移，以及转完是否已经对准。
    pub fn turn_to(&self, at: Vec3) -> (Vec2, bool) {
        let p = self.game.player();
        let d = at - self.eye();
        let yaw = d.x.atan2(-d.z);
        let pitch = (d.y / d.length().max(1e-4)).clamp(-1.0, 1.0).asin();
        let dyaw = (yaw - p.look.yaw + PI).rem_euclid(TAU) - PI;
        let dpitch = pitch.clamp(-p.cfg.pitch_limit, p.cfg.pitch_limit) - p.look.pitch;
        let most = TURN * DT;
        let done = dyaw.abs() <= most && dpitch.abs() <= most;
        let k = p.cfg.sensitivity;
        (
            Vec2::new(dyaw.clamp(-most, most) / k, -dpitch.clamp(-most, most) / k),
            done,
        )
    }

    /// 转头直到对准 `at`。
    pub fn aim(&mut self, at: Vec3) {
        for _ in 0..40 {
            let (mouse_delta, done) = self.turn_to(at);
            let mut input = FrameInput {
                mouse_delta,
                ..FrameInput::default()
            };
            input.movement.sneak = self.sneaking;
            self.tick(input);
            if done {
                return;
            }
        }
    }
}
