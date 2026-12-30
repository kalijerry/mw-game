//! 后台拼未合批生物的 CPU 网格。窗口线程仍以当前画面状态决定能否使用结果。

use mw_scene::voxel::actor_mesh::{actor_meshes, ActorDraw};
use mw_scene::voxel::creature::CreatureSkin;
use mw_scene::voxel::ChunkMesh;
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::sync::Arc;

/// 小批次直接拼，省去唤醒和收发。
const MIN_ACTORS: usize = 8;
/// 只在相机和实体位置变化很小时使用上一帧的网格，单位为格。
const MAX_STEP: f64 = 0.25;
const MAX_TURN: f32 = 0.25;
const RETRY_FRAMES: u64 = 8;

struct Snapshot {
    draws: Vec<ActorDraw>,
    revision: u64,
    eye: [f64; 3],
    epoch: u64,
}

impl Snapshot {
    fn matches(&self, next: &Self) -> bool {
        self.revision.checked_add(1) == Some(next.revision)
            && self.epoch == next.epoch
            && nearby(self.eye, next.eye)
            && self.draws.len() == next.draws.len()
            && self
                .draws
                .iter()
                .zip(&next.draws)
                .all(|(a, b)| follows(a, b))
    }

    fn meshes(&self) -> Vec<ChunkMesh> {
        actor_meshes(&self.draws, self.revision)
    }
}

fn nearby(a: [f64; 3], b: [f64; 3]) -> bool {
    let [dx, dy, dz] = std::array::from_fn(|i| a[i] - b[i]);
    dx * dx + dy * dy + dz * dz <= MAX_STEP * MAX_STEP
}

fn same_creature(a: Option<&CreatureSkin>, b: Option<&CreatureSkin>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => {
            a.species == b.species
                && a.tiles == b.tiles
                && a.down == b.down
                && match (&a.model, &b.model) {
                    (None, None) => true,
                    (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                    _ => false,
                }
        }
        _ => false,
    }
}

fn follows(a: &ActorDraw, b: &ActorDraw) -> bool {
    let (old, new) = (&a.actor, &b.actor);
    let pose_turn = b.anim.yaw.unwrap_or(new.yaw) - a.anim.yaw.unwrap_or(old.yaw);
    // 箭位置和朝向必须准确。步态可以落后一帧，战斗动作和受击反馈随当前帧。
    old.id == new.id
        && old.kind_name == new.kind_name
        && nearby(old.pos, new.pos)
        && (old.yaw - new.yaw).abs() <= MAX_TURN
        && pose_turn.abs() <= MAX_TURN
        && old.tilt == new.tilt
        && old.half_width == new.half_width
        && old.height == new.height
        && a.arrow == b.arrow
        && (a.arrow.is_none() || (old.pos == new.pos && old.yaw == new.yaw))
        && a.tile == b.tile
        && a.eye_tile == b.eye_tile
        && a.skin == b.skin
        && same_creature(a.creature.as_ref(), b.creature.as_ref())
        && a.tip == b.tip
        && a.block_light == b.block_light
        && a.sky_light == b.sky_light
        && a.hurt == b.hurt
        && a.anim.coil == b.anim.coil
        && a.anim.lunge == b.anim.lunge
        && a.anim.clock <= b.anim.clock
}

struct Prepared {
    snapshot: Snapshot,
    meshes: Vec<ChunkMesh>,
}

struct Worker {
    submit: SyncSender<Snapshot>,
    ready: Receiver<Prepared>,
    // 从投递到窗口线程取走结果，这一批一直占着后台缓冲。
    pending: bool,
}

impl Worker {
    fn start() -> Option<Self> {
        let (submit, jobs) = mpsc::sync_channel::<Snapshot>(1);
        let (done, ready) = mpsc::sync_channel(1);
        let _thread = std::thread::Builder::new()
            .name("moving-actor-meshes".into())
            .spawn(move || {
                while let Ok(snapshot) = jobs.recv() {
                    let meshes = {
                        let _zone = mw_telemetry::trace::Span::named("moving.actor_meshes");
                        snapshot.meshes()
                    };
                    if done.try_send(Prepared { snapshot, meshes }).is_err() {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self {
            submit,
            ready,
            pending: false,
        })
    }
}

#[derive(Default)]
pub(super) struct Prepare {
    started: bool,
    worker: Option<Worker>,
    retry_at: u64,
}

impl Prepare {
    fn take_ready(&mut self) -> Option<Prepared> {
        let worker = self.worker.as_mut()?;
        match worker.ready.try_recv() {
            Ok(prepared) => {
                worker.pending = false;
                Some(prepared)
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.worker = None;
                None
            }
        }
    }

    pub(super) fn meshes(
        &mut self,
        draws: Vec<ActorDraw>,
        revision: u64,
        eye: [f64; 3],
        epoch: u64,
    ) -> Vec<ChunkMesh> {
        let snapshot = Snapshot {
            draws,
            revision,
            eye,
            epoch,
        };
        let ready = self.take_ready();
        if snapshot.draws.len() < MIN_ACTORS || revision < self.retry_at {
            return snapshot.meshes();
        }
        if !self.started {
            self.started = true;
            if std::env::var_os("MW_SYNC_ACTOR_MESHES").is_none_or(|value| value != "1") {
                self.worker = Worker::start();
            }
        }
        // 接连失配时隔几帧再试，以免窗口线程和后台反复拼同一帧。
        if ready
            .as_ref()
            .is_some_and(|p| !p.snapshot.matches(&snapshot))
        {
            self.retry_at = revision.saturating_add(RETRY_FRAMES);
            return snapshot.meshes();
        }
        let meshes = if let Some(mut prepared) = ready {
            for mesh in &mut prepared.meshes {
                mesh.revision = revision;
            }
            prepared.meshes
        } else {
            snapshot.meshes()
        };
        if let Some(worker) = self.worker.as_mut().filter(|worker| !worker.pending) {
            worker.pending = worker.submit.try_send(snapshot).is_ok();
        }
        meshes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_scene::voxel::actors::ActorRenderInstance;

    fn frame(revision: u64) -> Snapshot {
        let draws = (0..MIN_ACTORS)
            .map(|i| ActorDraw {
                actor: ActorRenderInstance {
                    id: i as u64,
                    kind_name: "base:wanderer".into(),
                    pos: [1.0, 2.0, 3.0],
                    yaw: 0.0,
                    tilt: [0.0; 2],
                    half_width: 0.3,
                    height: 1.4,
                },
                tile: 1,
                eye_tile: 2,
                skin: None,
                creature: None,
                arrow: None,
                tip: Default::default(),
                anim: Default::default(),
                block_light: 0,
                sky_light: 255,
                hurt: 0.0,
            })
            .collect();
        Snapshot {
            draws,
            revision,
            eye: [0.0; 3],
            epoch: 1,
        }
    }

    #[test]
    fn refuses_discontinuities_and_interaction_changes() {
        let was = frame(1);
        let changes: [fn(&mut Snapshot); 9] = [
            |f| f.revision += 1,
            |f| f.epoch += 1,
            |f| f.eye = [0.2, 0.2, 0.0],
            |f| f.draws[0].actor.pos[1] += 1.0,
            |f| f.draws.swap(0, 1),
            |f| f.draws[0].tile += 1,
            |f| f.draws[0].block_light += 1,
            |f| f.draws[0].hurt = 1.0,
            |f| f.draws[0].anim.lunge = 0.5,
        ];
        assert!(was.matches(&frame(2)));
        for edit in changes {
            let mut next = frame(2);
            edit(&mut next);
            assert!(!was.matches(&next));
        }
        let mut arrow = frame(1);
        let mut next = frame(2);
        arrow.draws[0].arrow = Some([1, 2, 3]);
        next.draws[0].arrow = arrow.draws[0].arrow;
        next.draws[0].actor.pos[0] += 0.01;
        assert!(!arrow.matches(&next));
    }

    #[test]
    fn uses_an_adjacent_result_then_falls_back_with_a_job_still_pending() {
        let (submit, jobs) = mpsc::sync_channel(1);
        let (done, ready) = mpsc::sync_channel(1);
        let mut prepare = Prepare {
            started: true,
            worker: Some(Worker {
                submit,
                ready,
                pending: false,
            }),
            ..Default::default()
        };
        let first = frame(1);
        let expected_first = first.meshes();
        let drawn = prepare.meshes(first.draws, first.revision, first.eye, first.epoch);
        assert_eq!(drawn, expected_first);
        let first = jobs.try_recv().unwrap();
        assert!(done
            .try_send(Prepared {
                meshes: first.meshes(),
                snapshot: first,
            })
            .is_ok());

        let mut second = frame(2);
        second.draws[0].actor.pos[0] += 0.1;
        let drawn = prepare.meshes(second.draws, second.revision, second.eye, second.epoch);
        assert_eq!(drawn[0].revision, 2);
        assert_eq!(drawn[0].opaque, expected_first[0].opaque);
        assert_eq!(jobs.try_recv().unwrap().revision, 2);

        let third = frame(3);
        let expected_third = third.meshes();
        let drawn = prepare.meshes(third.draws, third.revision, third.eye, third.epoch);
        assert_eq!(drawn, expected_third);
        assert!(matches!(jobs.try_recv(), Err(TryRecvError::Empty)));
    }
}
