//! 玩家快照整批替换，短距离按稳定编号插值，撤销或断开当帧消失。
use glam::{IVec3, Quat, Vec3};
use mw_graphics::players::Avatar;
use mw_net::{Aboard, NetSession, PlayerPose, SessionState, VisiblePlayer};
use mw_play::VoxelGame;
use mw_player::{Medium, VoxelView};
use mw_world::{BlockPos, BlockRegistry};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

const LEASE: Duration = Duration::from_millis(3500);

#[derive(Default)]
pub(super) struct Peers {
    connected: bool,
    visible: BTreeMap<u64, Track>,
}

struct Track {
    name: String,
    previous: PlayerPose,
    current: PlayerPose,
    received: Instant,
    phase: f32,
    stride: f32,
}

impl Peers {
    pub(super) fn connection(&mut self, state: &SessionState) {
        self.connected = matches!(state, SessionState::Connected { .. });
        if !self.connected {
            self.visible.clear();
        }
    }

    /// 换维度：旧维度里的玩家不再可见，等新维度的可见集合到达。
    pub(super) fn dimension_changed(&mut self) {
        self.visible.clear();
    }

    pub(super) fn send(&mut self, game: &VoxelGame, session: Option<&NetSession>) {
        let Some(session) = session else {
            return;
        };
        if !self.connected || !game.remote_ready() {
            self.visible.clear();
            session.set_pose(None);
            return;
        }
        let player = game.player();
        session.set_pose(Some(PlayerPose {
            feet: player.body.pos.to_array(),
            yaw: player.look.yaw.rem_euclid(std::f32::consts::TAU),
            pitch: player.look.pitch,
            aboard: game.aboard().map(|(space, feet, yaw, pitch)| Aboard {
                space,
                feet: feet.to_array(),
                yaw: yaw.rem_euclid(std::f32::consts::TAU),
                pitch,
            }),
        }));
    }

    pub(super) fn apply(
        &mut self,
        game: &mut VoxelGame,
        correction: Option<PlayerPose>,
        players: Vec<VisiblePlayer>,
        received: Instant,
    ) {
        if !self.connected || received.elapsed() >= LEASE {
            return;
        }
        if let Some(pose) = correction {
            let kept = pose
                .aboard
                .is_some_and(|a| game.put_aboard(a.space, a.feet.into(), a.yaw, a.pitch));
            if !kept {
                game.player_mut().teleport(Vec3::from_array(pose.feet));
            }
        }
        self.replace(game, players, received);
    }

    fn replace(&mut self, game: &VoxelGame, players: Vec<VisiblePlayer>, received: Instant) {
        let old = std::mem::take(&mut self.visible);
        for p in players {
            let mut t = Track {
                name: p.name,
                previous: p.pose,
                current: p.pose,
                received,
                phase: 0.,
                stride: 0.,
            };
            if let Some(prev) = old.get(&p.id) {
                let step = Step::between(game, &prev.current, &p.pose);
                let delta = step.to - step.from;
                if delta.length() < 3.
                    && received.saturating_duration_since(prev.received)
                        < Duration::from_millis(400)
                {
                    t.previous = prev.current;
                    t.stride = delta.x.hypot(delta.z);
                    t.phase = prev.phase;
                }
            }
            t.phase += t.stride * 3.5;
            self.visible.insert(p.id, t);
        }
    }

    pub(super) fn avatars(&self, game: &VoxelGame, eye: Vec3) -> Vec<Avatar<'_>> {
        self.visible
            .iter()
            .filter_map(|(&id, t)| {
                if t.received.elapsed() >= LEASE {
                    return None;
                }
                let alpha = (t.received.elapsed().as_secs_f32() / 0.08).min(1.);
                let step = Step::between(game, &t.previous, &t.current);
                let (feet, turn) = step.at(game, alpha);
                let head = feet + turn * Vec3::Y * 1.6;
                let delta = head - eye;
                let distance = delta.length();
                let cell = feet.floor().as_ivec3();
                if distance < 0.5
                    || distance > game.view_distance() as f32 * 16.
                    || (step.space.is_none()
                        && game.block(BlockPos::new(cell.x, cell.y, cell.z)).is_none())
                {
                    return None;
                }
                let show = distance <= 40.
                    && mw_player::raycast(&Occlusion(game), eye, delta, distance).is_none();
                let yaw = step.yaw[1] - step.yaw[0];
                Some(Avatar {
                    id,
                    feet,
                    turn,
                    yaw: step.yaw[0] + yaw.sin().atan2(yaw.cos()) * alpha,
                    pitch: step.pitch[0] + (step.pitch[1] - step.pitch[0]) * alpha,
                    swing: (t.phase - (1. - alpha) * t.stride * 3.5).sin() * t.stride.min(0.55),
                    label: show.then_some(t.name.as_str()),
                })
            })
            .collect()
    }
}

/// 一名玩家两次快照之间怎么走。都在同一座环上时用格子坐标，环转得再快也不会从甲板上滑开。
struct Step {
    space: Option<u32>,
    from: Vec3,
    to: Vec3,
    yaw: [f32; 2],
    pitch: [f32; 2],
}

impl Step {
    fn between(game: &VoxelGame, a: &PlayerPose, b: &PlayerPose) -> Self {
        let decks = a.aboard.zip(b.aboard).filter(|(a, b)| {
            a.space == b.space && game.deck_spot(b.space, b.feet.into()).is_some()
        });
        match decks {
            Some((a, b)) => Self {
                space: Some(b.space),
                from: a.feet.into(),
                to: game.deck_near(a.feet.into(), b.feet.into()),
                yaw: [a.yaw, b.yaw],
                pitch: [a.pitch, b.pitch],
            },
            None => Self {
                space: None,
                from: a.feet.into(),
                to: b.feet.into(),
                yaw: [a.yaw, b.yaw],
                pitch: [a.pitch, b.pitch],
            },
        }
    }

    /// 走到 `alpha` 时在主世界的位置，以及脚下的歪斜。
    fn at(&self, game: &VoxelGame, alpha: f32) -> (Vec3, Quat) {
        let at = self.from.lerp(self.to, alpha);
        let spot = self.space.and_then(|key| game.deck_spot(key, at));
        spot.unwrap_or((at, Quat::IDENTITY))
    }
}

struct Occlusion<'a>(&'a VoxelGame);
impl VoxelView for Occlusion<'_> {
    fn medium(&self, cell: IVec3) -> Medium {
        if self
            .0
            .block(BlockPos::new(cell.x, cell.y, cell.z))
            .is_some_and(|id| !self.0.registry().is_opaque(id))
        {
            Medium::Air
        } else {
            Medium::Solid
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replacement_and_disconnect_remove_old_tracks() {
        let cfg = mw_stream::StreamConfig::default();
        let game = VoxelGame::open(None, 1, cfg).unwrap();
        let mut peers = Peers::default();
        let user = VisiblePlayer {
            id: 5,
            name: "林间".into(),
            pose: PlayerPose::default(),
        };
        peers.replace(&game, vec![user.clone()], Instant::now());
        peers.replace(&game, vec![user.clone()], Instant::now());
        assert_eq!(peers.visible.len(), 1);
        peers.replace(&game, Vec::new(), Instant::now());
        assert!(peers.visible.is_empty());
        peers.replace(&game, vec![user], Instant::now());
        peers.connection(&SessionState::Connecting);
        assert!(peers.visible.is_empty());
    }
}

#[cfg(all(test, feature = "factory"))]
mod deck_live;
