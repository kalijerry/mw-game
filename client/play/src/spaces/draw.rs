//! 附着空间的画面：建网格，给出每个空间这一帧画在哪。渲染器照单上传，不认识载具。
use super::shell::{around, Shell};
use super::{Outlook, SpaceHost};
use crate::game::VoxelGame;
use glam::{DQuat, DVec3, Vec3};
use mw_landmark::detail;
use mw_motion::Pose;
use mw_scene::voxel::{ChunkMesh, Placement, RingBend, SpaceId};
use mw_space_store::SpaceKey;
use mw_stream::{mesh_part, SlotMap};
use mw_world::{coord, delta3, ChunkMesher, ChunkPos, GreedyMesher, Light, LodMesher, World};
use std::collections::{BTreeMap, BTreeSet};
mod paint_vehicles;

/// 放回世界以后再画几帧，等世界那边的网格建好，免得闪一下。
const LINGER: u8 = 8;
/// 周围亮度差到这么多级才重建网格。
const NOTICE: u8 = 2;
/// 每帧最多几辆载具换档。
const SWAPS: u8 = 2;

/// 一个空间这一帧的画面。
pub struct SpaceFrame {
    pub id: SpaceId,
    pub place: Placement,
    /// 和上一帧接不上，这一帧不算运动。
    pub cut: bool,
    /// 太远或融进雾里，这一帧不画；网格留在渲染器上。
    pub hidden: bool,
    /// 弯成大环的空间给出尺寸，平直的为 `None`。
    pub bend: Option<RingBend>,
    pub meshes: Vec<ChunkMesh>,
    pub removed: Vec<[i32; 3]>,
}

/// 全部空间这一帧的画面。先去掉 `gone`，再处理 `frames`。
#[derive(Default)]
pub struct SpaceDraws {
    pub gone: Vec<SpaceId>,
    pub frames: Vec<SpaceFrame>,
}

/// 渲染器上已有的一个空间。
struct Drawn {
    chunks: BTreeSet<ChunkPos>,
    place: Placement,
    light: Light,
    /// 网格用的是 [`detail::STEPS`] 里的第几档。
    level: usize,
    /// 空间没了以后还画几帧。
    linger: u8,
}

/// 画面这一侧记住的东西。
#[derive(Default)]
pub(super) struct Painter {
    slots: Option<SlotMap>,
    drawn: BTreeMap<SpaceKey, Drawn>,
    revision: u64,
    /// 太远或融进雾里、不更新的载具。
    asleep: BTreeSet<SpaceKey>,
}

impl Painter {
    pub fn slots(&self) -> Option<&SlotMap> {
        self.slots.as_ref()
    }

    pub fn new(slots: SlotMap) -> Self {
        Self {
            slots: Some(slots),
            ..Self::default()
        }
    }
}

pub(in crate::spaces) fn placement(pose: &Pose) -> Placement {
    Placement {
        at: DVec3::from(pose.at),
        turn: DQuat::from_array(pose.turn.0).normalize(),
    }
}

impl SpaceHost {
    /// 换维度时渲染器上要撤下的空间。换回来以后会重新上传。
    pub(crate) fn withdraw(&mut self) -> Vec<SpaceId> {
        let drawn = std::mem::take(&mut self.painter.drawn);
        let mut gone = self.looks.withdraw();
        gone.extend(drawn.into_keys().map(|k| SpaceId(k.0)));
        #[cfg(feature = "factory")]
        gone.extend(self.rotors.withdraw());
        #[cfg(feature = "factory")]
        gone.extend(self.landmarks.iter_mut().flat_map(|l| l.withdraw()));
        gone.extend(self.frontier.withdraw());
        gone.extend(self.hamlets.withdraw());
        gone.extend(self.fall.withdraw());
        gone.extend(self.build_silhouettes.withdraw());
        gone
    }

    /// 一辆载具画多亮，0..=255：方块光、天光。
    pub(super) fn light_of(&self, key: SpaceKey) -> [u8; 2] {
        let drawn = self.painter.drawn.get(&key);
        drawn.map_or([0, 255], |d| [d.light.block * 17, d.light.sky * 17])
    }

    /// 载具远得看不见，车轮和桨也不用画。
    pub(super) fn asleep(&self, key: SpaceKey) -> bool {
        self.painter.asleep.contains(&key)
    }

    fn paint(&mut self, world: &World, out: &mut SpaceDraws) {
        let Some(slots) = self.painter.slots.clone() else {
            return;
        };
        self.paint_rings(&*slots, out);
        self.paint_vehicles(world, &slots, out);
        self.paint_space_falls(world, out);
    }
}
