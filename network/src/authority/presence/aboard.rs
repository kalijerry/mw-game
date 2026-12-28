//! 站在会动的结构上时的位置核对。
//!
//! 客户端报格子坐标，主世界坐标由服务端按结构此刻的姿态算出，所以结构带着人走不占速度预算。
//! 在同一个结构里走动，按格子里的真实位移限速、按格子里的方块查碰撞。上下结构时两端都换成
//! 主世界坐标比较，眼睛经过的路线不能穿过方块，落点要容得下身体。
use super::frame_drift;
use super::motion::{
    body_height, chunk, clear_with_height, eye_height, path_clear_with_height, posture, Budget,
};
use super::physics;
use super::way::{boxes, cell, Around, Point};
use super::{AuthorityState, Entry};
use crate::authority::decks::Deck;
use crate::authority::{Aboard, PlayerPose};
use mw_coord::coord;
use mw_player::Posture;
use mw_session::PlayerId;
use mw_space::Hold;
use mw_wire::{MotionMode, MotionState};
use mw_world::BlockPos;

/// 身体中段离脚底多高。和眼睛一起用来查人是否穿进别的坐标系里的方块。
const WAIST: f64 = 0.9;
/// 结构留人的范围之外再放宽多少，格。
const HOLD_SLACK: f64 = 1.0;
/// 往下找立足处找多深，格。比一次跳跃高一点。
const BELOW: i32 = 2;

impl AuthorityState {
    /// 玩家此刻的位姿。站在结构上的人跟着结构走，主世界坐标要按现在的姿态重算。
    pub(super) fn pose_now(&self, id: PlayerId, entry: &Entry) -> PlayerPose {
        let mut pose = entry.pose;
        // 编号只在所在维度里有意义；换进来的不是那个维度时用上次算好的位置。
        if let Some(a) = pose
            .aboard
            .filter(|_| self.route.dims.current(id).dim == self.route.cur_dim)
        {
            if let Some(deck) = self.decks.at(a.space, self.world.now_ms()) {
                pose.feet = deck.placed.point_out(wide(a.feet));
            }
        }
        pose
    }

    /// 玩家站在哪个附着空间的哪里，在主世界时为空。
    pub(in crate::authority) fn aboard(&self, id: PlayerId) -> Option<Aboard> {
        let entry = self.presence.0.get(&id).filter(|e| self.live(id, e))?;
        entry.pose.aboard
    }

    /// 脚下的那块碎走、挖掉或者整个没了，人就不再算在结构上，留在主世界的那一点。
    ///
    /// 不放手的话，这里记的位置自己都通不过留人核对，玩家报什么都会被拉回来，永远下不去。
    pub(in crate::authority) fn let_go_adrift(&mut self) {
        let ms = self.world.now_ms();
        let adrift = |(&id, e): (&PlayerId, &Entry)| {
            // 编号只在所在维度里有意义，别的维度推进时查不到这座结构，不能当它没了。
            let here = self.route.dims.current(id).dim == self.route.cur_dim;
            let a = e.pose.aboard.filter(|_| here && self.live(id, e))?;
            let deck = self.decks.at(a.space, ms);
            let still = deck.is_some_and(|d| held(self, &d, &a));
            (!still).then(|| {
                let vel = deck
                    .map(|d| frame_drift::leave_vel(&d.placed, wide(a.feet), e.rel_vel, e.mode));
                (id, self.pose_now(id, e).feet, vel)
            })
        };
        let gone: Vec<_> = self.presence.0.iter().filter_map(adrift).collect();
        for (id, feet, vel) in gone {
            let (cap, _) = self.run_limits(id, self.creative(id));
            if let Some(entry) = self.presence.0.get_mut(&id) {
                frame_drift::apply_detach(entry, feet, vel, cap);
            }
        }
    }

    /// 站在这个附着空间上的人，坐标是空间自己的。
    pub(in crate::authority) fn riders(&self, space: u32) -> Vec<(PlayerId, [f32; 3])> {
        let all = self.presence.0.keys();
        all.filter_map(|&id| Some((id, self.aboard(id).filter(|a| a.space == space)?.feet)))
            .collect()
    }
}

/// 核对一次至少有一端在结构上的移动，返回采纳的位姿、剩余预算、局部相对速度与运动模式。
pub(super) fn step(
    st: &AuthorityState,
    ticket: &[u8; 32],
    (pose, budget, prev_vel, prev_mode, prev_ms): (&PlayerPose, &Budget, [f32; 3], MotionMode, u64),
    proposed: PlayerPose,
    (ms, creative): (u64, bool),
    claimed: Option<&MotionState>,
) -> Option<(PlayerPose, Budget, [f32; 3], MotionMode)> {
    // 结构没了的人按最后的主世界位置算。
    let from = pose
        .aboard
        .and_then(|a| Some((a, st.decks.at(a.space, ms)?)));
    let to = match proposed.aboard {
        None => None,
        Some(mut a) => {
            let deck = st.decks.at(a.space, ms)?;
            a.feet = narrow(deck.placed.grid.unwind(wide(a.feet)));
            held(st, &deck, &a).then_some(())?;
            Some((a, deck))
        }
    };
    let feet = match &to {
        Some((a, deck)) => deck.placed.point_out(wide(a.feet)),
        None => proposed.feet,
    };
    st.grants.authorize(ticket, chunk(feet))?;
    let player_id = st.grants.authorize_any(ticket).map(|(p, _)| p);
    let is_seated = to
        .as_ref()
        .is_some_and(|(a, _)| player_id.is_some_and(|p| st.decks.seated(p, a.space, a.feet)));
    let sample = physics::sample_frame(st, to.as_ref().map(|(a, _)| a.space), ms);
    let free_float = to.as_ref().is_some_and(|(a, deck)| {
        !is_seated && !stands(st, deck, wide(a.feet)) && matches!(deck.hold, Hold::Touch { .. })
    });
    physics::verify_declared_motion(claimed, is_seated, free_float, creative).ok()?;
    let dt = ms.saturating_sub(prev_ms) as f32 * 0.001;
    let (budget, rel_vel, mode) = match (&from, &to) {
        // 坐上驾驶位已经由命令核对过；座位顶上再矮也坐得下。
        (_, Some(_)) if is_seated => (budget.restart(ms), [0.0; 3], MotionMode::Seated),
        (Some((a, deck)), Some((b, _))) if a.space == b.space => walk(
            st,
            ticket,
            deck,
            (a, b),
            (budget, prev_vel, prev_mode, dt, &sample, free_float),
            (ms, creative, posture(&proposed)),
        )?,
        _ => {
            let height = body_height(&proposed);
            let from_eye_h = eye_height(pose);
            let eye_h = eye_height(&proposed);
            let eye = height_at(&from, pose.feet, from_eye_h);
            let [new_eye, new_waist] =
                [eye_h, WAIST.min(eye_h)].map(|up| height_at(&to, proposed.feet, up));
            let way = std::array::from_fn(|i| (new_eye[i] - eye[i]) as f32);
            let budget = budget.switch(ms, way, creative)?;
            let fits = match &to {
                Some((a, deck)) => path_clear_with_height(
                    &mut |p| Some(boxes(st, deck, p)),
                    wide(a.feet),
                    wide(a.feet),
                    height,
                ),
                None => clear_with_height(st, ticket, feet, feet, height),
            };
            let around = Around::new(st, ticket, ms);
            // 身体翻了过来，眼睛没碰到东西不代表腰没有。
            let open = around.arrives(eye, new_eye) && around.arrives(new_eye, new_waist);
            if !(fits && open) {
                return None;
            }
            let mut budget = budget;
            let src = from.as_ref().map(|(a, f)| {
                let p = wide(a.feet);
                (&f.placed, [p[0], p[1] + from_eye_h, p[2]])
            });
            let dst = to.as_ref().map(|(_, d)| &d.placed);
            let cap = player_id.map_or(22., |id| st.run_limits(id, creative).0);
            let (mode, vel) = frame_drift::switch_with_budget(
                &mut budget,
                src,
                dst,
                new_eye,
                (prev_vel, prev_mode),
                (free_float, way, dt),
                cap,
            );
            (budget, vel, mode)
        }
    };
    let pose = PlayerPose {
        feet,
        aboard: to.map(|(a, _)| a),
        ..proposed
    };
    Some((pose, budget, rel_vel, mode))
}

/// 在同一个结构里走动，复用 `mw-physics` 核算合法被动滑移并保留碰撞与悬空检查。
fn walk(
    st: &AuthorityState,
    ticket: &[u8; 32],
    deck: &Deck<'_>,
    (a, b): (&Aboard, &Aboard),
    (budget, prev_vel, prev_mode, dt, sample, free_float): (
        &Budget,
        [f32; 3],
        MotionMode,
        f32,
        &mw_physics::FrameSample,
        bool,
    ),
    (ms, creative, posture): (u64, bool, Posture),
) -> Option<(Budget, [f32; 3], MotionMode)> {
    let grid = &deck.placed.grid;
    let start = wide(a.feet);
    let end = grid.near(wide(b.feet), start);
    // 弯曲的格子各处疏密不同，取两端里较长的真实长度。
    let paces = [start, end].map(|p| grid.pace(p, [1.0; 3]));
    let way = std::array::from_fn(|i| ((end[i] - start[i]) / paces[0][i].min(paces[1][i])) as f32);
    let passive =
        frame_drift::passive_drift_placed(&deck.placed, sample, a.feet, prev_vel, prev_mode, dt);
    let budget = physics::consume_with_passive(budget, ms, way, passive, creative)?;
    // 从座位下到旁边的甲板要绕过椅子，不走直线，只查落点。
    let down =
        st.decks.beside_seat(a.space, a.feet, 0.1) && st.decks.beside_seat(a.space, b.feet, 1.2);
    let first = if down { end } else { start };
    let pose = PlayerPose {
        crouching: posture == Posture::Crouching,
        prone: posture == Posture::Prone,
        ..Default::default()
    };
    let (height, eye_h) = (body_height(&pose), eye_height(&pose));
    let clear = path_clear_with_height(&mut |p| Some(boxes(st, deck, p)), first, end, height);
    // 结构旁边的主世界方块也挡人，不能借着结构的坐标穿过去。
    let around = Around::new(st, ticket, ms);
    let open = [eye_h, WAIST.min(eye_h)].into_iter().all(|up| {
        let [p, q] = [a, b].map(|a| {
            let [x, y, z] = wide(a.feet);
            deck.placed.point_out([x, y + up, z])
        });
        around.passes(p, q, Some(a.space))
    });
    if !(clear && open) {
        return None;
    }
    let (mode, vel) = physics::infer_motion(false, free_float, way, passive, dt);
    Some((budget, vel, mode))
}

/// 主世界里走动时，附着空间的方块也挡人。沿途的主世界方块另由 [`clear`] 细查。
pub(super) fn beside(
    st: &AuthorityState,
    ticket: &[u8; 32],
    from: Point,
    to: Point,
    ms: u64,
    posture: Posture,
) -> bool {
    let around = Around::new(st, ticket, ms);
    let eye_h = f64::from(posture.eye_height());
    around.decks.is_empty()
        || [eye_h, WAIST.min(eye_h)].into_iter().all(|up| {
            let [p, q] = [from, to].map(|feet| height_at(&None, feet, up));
            around.passes(p, q, None)
        })
}

/// 供持久化恢复复用的留人范围检查。
pub(super) fn held_check(st: &AuthorityState, deck: &Deck<'_>, a: &Aboard) -> bool {
    held(st, deck, a)
}

/// 是否还在结构的留人范围里。站在高楼上的人离地面再远也还在，所以脚下不远有方块也算。
fn held(st: &AuthorityState, deck: &Deck<'_>, a: &Aboard) -> bool {
    match deck.hold {
        Hold::Field { leave, .. } => {
            f64::from(a.feet[1]) <= leave + HOLD_SLACK || stands(st, deck, wide(a.feet))
        }
        // 载具没有自己的重力，脚下有甲板才算在上面。
        Hold::Touch { .. } => stands(st, deck, wide(a.feet)),
        // 炉子的环只能看，不能站上去。
        Hold::Never => false,
    }
}

/// 脚下几格之内有方块可踩，跳起来和站在方块边上的都算。
fn stands(st: &AuthorityState, deck: &Deck<'_>, feet: Point) -> bool {
    let at = cell(feet);
    (-1..=1).any(|x| {
        (-1..=1).any(|z| {
            (-BELOW..=0).any(|y| {
                let p = BlockPos::new(at.x + x, at.y + coord(y), at.z + z);
                !boxes(st, deck, p).is_empty()
            })
        })
    })
}

/// 脚底往上 `up` 格处在主世界的位置。
fn height_at(at: &Option<(Aboard, Deck<'_>)>, feet: Point, up: f64) -> Point {
    let raise = |[x, y, z]: Point| [x, y + up, z];
    match at {
        Some((a, deck)) => deck.placed.point_out(raise(wide(a.feet))),
        None => raise(feet),
    }
}

fn wide(p: [f32; 3]) -> Point {
    p.map(f64::from)
}

fn narrow(p: Point) -> [f32; 3] {
    p.map(|v| v as f32)
}
