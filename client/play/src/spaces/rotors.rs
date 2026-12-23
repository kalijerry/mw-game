//! 巨构成形后原地转的部分：熔星炉的两道斜环、三轴天仪的三道套环。
//!
//! 它们不存盘：有没有看巨构是否成形，转到哪看游戏时间，读档后自然接上。方块不能挖放，人碰到
//! 会被推开，踩上去也不跟着走。同一种巨构共用同一份方块和网格。
mod build;
mod formed;

use super::draw::{placement, SpaceDraws, SpaceFrame};
use super::{Outlook, SpaceHost};
use build::build;
use mw_landmark::detail;
use mw_mod_structure::{Facing, Turning, TURNINGS};
use mw_motion::{Act, Drive, Pose, Quat, Rig, Seat, Time};
use mw_scene::voxel::{ChunkMesh, SpaceId};
use mw_space::{Grid, Hold, Placed};
use mw_space_store::{SpaceKey, Spaces};
use mw_space_walk::Nearby;
use mw_stream::SlotMap;
use mw_world::{BlockId, BlockPos, Registry};
use std::collections::BTreeMap;
use std::f64::consts::FRAC_PI_2;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;

/// 从这里起编号，避开存盘的空间。
const FIRST_KEY: u32 = 1 << 31;

type Cells = Vec<([i32; 3], BlockId)>;

/// 与 [`detail::STEPS`] 一一对应的网格。
type Levels = [Vec<ChunkMesh>; 3];

enum Look {
    /// 后台在建网格。
    Building(Receiver<Levels>),
    Ready(Levels),
    /// 建不出来，这一道只能碰到、看不见。
    Failed,
}

/// 一个会转的部分的方块和网格，同一种巨构共用。
struct Part {
    cells: SpaceKey,
    look: Look,
}

/// 一座巨构上会转的一个部分。
struct Turner {
    key: SpaceKey,
    part: usize,
    pose: Pose,
    /// 渲染器上已经有它。
    shown: bool,
    /// 用哪一档。
    level: usize,
    /// 渲染器上是哪一档的网格。
    sent: Option<usize>,
}

/// 一座成形的巨构。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Giant {
    /// [`TURNINGS`] 里的第几种。
    pub kind: usize,
    pub at: BlockPos,
    pub facing: Facing,
}

/// 熔星炉在 [`TURNINGS`] 里排第几。
const STAR_FORGE: usize = 0;
/// 三轴天仪排第几。
const GYRO_FORGE: usize = 1;

/// 一个维度里全部会转的部分。
#[derive(Default)]
pub(super) struct Rotors {
    store: Spaces,
    /// 各种巨构的部分，第一座成形时才建，没建的是空的。
    parts: [Vec<Part>; TURNINGS.len()],
    giants: BTreeMap<BlockPos, (Giant, Vec<Turner>)>,
    made: u32,
    /// 拆掉的，等渲染器撤下。
    gone: Vec<SpaceId>,
}

/// 一座巨构各部分在某一刻的姿态，次序同 [`Turning::rotors`]。
fn poses(turning: &Turning, controller: BlockPos, facing: Facing, now_ms: u64) -> Vec<Pose> {
    let core = controller.offset(facing.rotate(turning.center));
    let yaw = match facing {
        Facing::North => 0.0,
        Facing::East => -FRAC_PI_2,
        Facing::South => 2.0 * FRAC_PI_2,
        Facing::West => FRAC_PI_2,
    };
    let yaw = Quat::about([0.0, 1.0, 0.0], yaw);
    let core = [core.x, core.y, core.z].map(|v| f64::from(v) + 0.5);
    let mut rig = Rig::new();
    let mut ids = Vec::new();
    for rotor in turning.rotors {
        let tilt = Quat::about(rotor.tilt_axis, rotor.tilt_degrees.to_radians());
        let parent = rotor.parent.and_then(|p| ids.get(p).copied());
        let seat = match parent {
            Some(_) => Seat {
                at: [0.0; 3],
                turn: tilt,
            },
            None => Seat {
                at: core,
                turn: yaw.then_inner(tilt),
            },
        };
        let drive = Drive::steady(0, 0.0, 1.0 / rotor.lap_seconds);
        // 数据写死在程序里，由 `mw-structure` 的测试保证挂得上。
        let Ok(id) = rig.add(parent, seat, Act::Spin(rotor.axis), drive) else {
            return Vec::new();
        };
        ids.push(id);
    }
    let now = Time::from_ms(i64::try_from(now_ms).unwrap_or(i64::MAX));
    ids.iter().filter_map(|&id| rig.pose(id, now)).collect()
}

impl Rotors {
    pub fn is_empty(&self) -> bool {
        self.giants.is_empty()
    }

    /// 跟上成形的巨构，并转到这一刻的角度。
    fn follow(
        &mut self,
        formed: &[Giant],
        now_ms: u64,
        registry: &Arc<Registry>,
        slots: Option<&SlotMap>,
    ) {
        let gone = &mut self.gone;
        self.giants.retain(|_, (giant, turners)| {
            let kept = formed.contains(giant);
            if !kept {
                gone.extend(turners.iter().filter(|t| t.shown).map(|t| SpaceId(t.key.0)));
            }
            kept
        });
        for &giant in formed {
            let turning = TURNINGS[giant.kind];
            if self.parts[giant.kind].is_empty() {
                self.parts[giant.kind] = build(turning, &mut self.store, registry, slots);
            }
            let made = &mut self.made;
            let (_, turners) = self.giants.entry(giant.at).or_insert_with(|| {
                let turners = (0..turning.rotors.len()).map(|part| {
                    *made += 1;
                    Turner {
                        key: SpaceKey(FIRST_KEY + *made),
                        part,
                        pose: Pose::REST,
                        shown: false,
                        level: 0,
                        sent: None,
                    }
                });
                (giant, turners.collect())
            });
            let poses = poses(turning, giant.at, giant.facing, now_ms);
            for (turner, pose) in turners.iter_mut().zip(poses) {
                turner.pose = pose;
            }
        }
    }

    fn turners(&self) -> impl Iterator<Item = (&Part, &Turner)> {
        self.giants.values().flat_map(|(giant, turners)| {
            let parts = &self.parts[giant.kind];
            turners.iter().filter_map(|t| Some((parts.get(t.part)?, t)))
        })
    }

    /// 走路时要避开的部分。
    pub fn nearby(&self) -> impl Iterator<Item = Nearby<'_>> {
        self.turners().filter_map(|(part, t)| {
            Some(Nearby {
                key: t.key,
                space: self.store.get(part.cells)?,
                placed: Placed {
                    grid: Grid::Straight,
                    pose: t.pose,
                },
                hold: Hold::Never,
                priority: 0,
            })
        })
    }

    /// 渲染器要撤下全部部分，例如换了维度。换回来时重发，不重建。
    pub fn withdraw(&mut self) -> Vec<SpaceId> {
        let mut out = std::mem::take(&mut self.gone);
        for t in self.giants.values_mut().flat_map(|(_, turners)| turners) {
            t.sent = None;
            if std::mem::take(&mut t.shown) {
                out.push(SpaceId(t.key.0));
            }
        }
        out
    }

    fn paint(&mut self, outlook: Outlook, out: &mut SpaceDraws) {
        out.gone.append(&mut self.gone);
        for part in self.parts.iter_mut().flatten() {
            if let Look::Building(done) = &part.look {
                match done.try_recv() {
                    Ok(meshes) => part.look = Look::Ready(meshes),
                    Err(TryRecvError::Empty) => {}
                    Err(TryRecvError::Disconnected) => part.look = Look::Failed,
                }
            }
        }
        let turners = self.giants.values_mut();
        for (kind, t) in turners.flat_map(|(g, turners)| turners.iter_mut().map(|t| (g.kind, t))) {
            // 同一座的各部分按最大的那个算，一起换档。
            let size = TURNINGS[kind].size;
            let place = placement(&t.pose);
            let far = outlook.eye.distance(place.at.as_vec3()) - size / 2.0;
            let hidden = !detail::seen(far, size, outlook.sight);
            t.level = detail::level(far, t.level);
            // 各档的区块一样多，空的也在，换档时原地顶掉。
            let meshes = match &self.parts[kind][t.part].look {
                Look::Ready(levels) if !hidden && t.sent != Some(t.level) => {
                    t.sent = Some(t.level);
                    levels[t.level].clone()
                }
                _ => Vec::new(),
            };
            out.frames.push(SpaceFrame {
                id: SpaceId(t.key.0),
                place,
                hidden,
                cut: !std::mem::replace(&mut t.shown, true),
                bend: None,
                meshes,
                removed: Vec::new(),
            });
        }
    }
}

impl SpaceHost {
    pub(super) fn paint_rotors(&mut self, out: &mut SpaceDraws) {
        self.rotors.paint(self.outlook, out);
    }
}

#[cfg(test)]
mod tests;
