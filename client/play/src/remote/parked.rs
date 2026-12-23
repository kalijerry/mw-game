//! 联机时自己坐的和刚下来的载具照本机算的摆：服务端发来的位置在慢线路上要晚好几秒，
//! 照它摆，车会在下来的一刻跳回老远以外。
use crate::actors::ActorsState;
use crate::remote_life::RemoteActor;
use crate::vehicles::Vehicles;
use crate::VoxelGame;
use mw_runtime::{ActorPose, ActorRecord};
use mw_scene::voxel::actors::ActorRenderInstance;
use std::collections::{BTreeMap, BTreeSet};

/// 服务端说的和本机差到这么近就算跟上了，毫米。
const NEAR_MM: f64 = 300.0;
/// 一直对不上，或者坐着的那辆一直不在名单里，最多照本机的摆多久，秒。
const PATIENCE: f32 = 15.0;

/// 服务端的名单分区块来：载具越过区块边界时，旧区块已经划掉它，新区块还没报上来，慢线路上要空
/// 好一会儿。人还坐在上面，这段时间照旧留着它；一直不回来才是真的没了。
pub(crate) fn with_ridden(
    vehicles: &mut Vehicles,
    (previous, hurt, down): (
        &BTreeMap<u64, ActorRecord>,
        &BTreeMap<u64, u16>,
        &BTreeSet<u64>,
    ),
    actors: &ActorsState,
    told: impl IntoIterator<Item = RemoteActor>,
) -> Vec<RemoteActor> {
    let mut all: Vec<_> = told.into_iter().collect();
    let lost = vehicles
        .riding
        .filter(|id| all.iter().all(|a| a.id != *id))
        .and_then(|id| previous.get(&id));
    let Some(old) = lost else {
        vehicles.unseen = None;
        return all;
    };
    if *vehicles.unseen.get_or_insert(0.0) < PATIENCE {
        all.extend(actors.kind_name(old.kind).map(|kind| RemoteActor {
            id: old.id,
            kind: kind.to_owned(),
            pos_mm: old.pose.pos_mm,
            vel_mm_s: old.pose.vel_mm_s,
            yaw_mdeg: old.pose.yaw_mdeg,
            hurt_seq: hurt.get(&old.id).copied().unwrap_or(0),
            down: down.contains(&old.id),
        }));
    }
    all
}

/// 刚下来的那辆。
pub(crate) struct Parked {
    id: u64,
    pose: ActorPose,
    left: f32,
}

impl Parked {
    /// 又过了 `dt` 秒；等太久就不等了。
    pub(crate) fn wait(mut self, dt: f32) -> Option<Self> {
        self.left -= dt;
        (self.left > 0.0).then_some(self)
    }

    /// 服务端发来 `a`：还没跟上就换成本机的位置，返回 `true`；跟上了返回 `false`。
    fn hold(&self, a: &mut RemoteActor) -> bool {
        let far = |i: usize| self.pose.pos_mm[i] as f64 - a.pos_mm[i] as f64;
        let away = (0..3).map(|i| far(i).powi(2)).sum::<f64>().sqrt();
        if away <= NEAR_MM {
            return false;
        }
        a.pos_mm = self.pose.pos_mm;
        a.yaw_mdeg = self.pose.yaw_mdeg;
        true
    }
}

/// 收到一只生物的位置时先过一遍。
pub(crate) fn hold(parked: &mut Option<Parked>, a: &mut RemoteActor) {
    if parked.as_ref().is_some_and(|p| p.id == a.id && !p.hold(a)) {
        *parked = None;
    }
}

impl VoxelGame {
    /// 联机时从 `id` 上下来，它停在 `pose`。
    pub(crate) fn park_remote(&mut self, id: u64, pose: ActorPose) {
        let Some(life) = &mut self.remote_life else {
            return;
        };
        life.put(id, pose);
        self.vehicles.parked = Some(Parked {
            id,
            pose,
            left: PATIENCE,
        });
    }

    /// 自己坐着的按本机状态画，不等服务端回传。
    pub(crate) fn place_ridden_boat(&self, all: &mut [ActorRenderInstance]) {
        let Some((id, pos, yaw)) = self.ridden_pose() else {
            return;
        };
        if self.on_deck(id) {
            return;
        }
        for a in all.iter_mut().filter(|a| a.id == id) {
            (a.pos, a.yaw) = (pos, yaw);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::coord;

    fn told(x: i32) -> RemoteActor {
        RemoteActor {
            id: 7,
            kind: "base:boat".into(),
            pos_mm: [coord(x), 0, 0],
            vel_mm_s: [0; 3],
            yaw_mdeg: 0,
            hurt_seq: 0,
            down: false,
        }
    }

    #[test]
    fn a_left_boat_stays_where_it_was_until_the_server_catches_up() {
        let pose = ActorPose {
            pos_mm: [50_000, 0, 0],
            vel_mm_s: [0; 3],
            yaw_mdeg: 90_000,
        };
        let mut parked = Some(Parked {
            id: 7,
            pose,
            left: PATIENCE,
        });
        let mut old = told(1_000);
        hold(&mut parked, &mut old);
        assert_eq!((old.pos_mm, old.yaw_mdeg), ([50_000, 0, 0], 90_000));
        let mut now = told(49_900);
        hold(&mut parked, &mut now);
        assert_eq!(now.pos_mm, [49_900, 0, 0]);
        // 之后别人开走，照服务端的。
        let mut gone = told(80_000);
        hold(&mut parked, &mut gone);
        assert_eq!(gone.pos_mm, [80_000, 0, 0]);
    }

    #[test]
    fn it_does_not_wait_forever() {
        let pose = ActorPose {
            pos_mm: [0; 3],
            vel_mm_s: [0; 3],
            yaw_mdeg: 0,
        };
        let p = Parked {
            id: 7,
            pose,
            left: PATIENCE,
        };
        let p = p.wait(PATIENCE - 1.0).expect("还在等");
        assert!(p.wait(2.0).is_none());
    }
}
