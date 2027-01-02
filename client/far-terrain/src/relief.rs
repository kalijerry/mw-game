//! 为真实包络中的石桥保留中景间隙，和区块流共用上屏边界。

use crate::{FarTerrain, LandmarkUpdate};
use glam::DVec3;
use mw_landmark::Relief;
use mw_scene::voxel::SpaceId;
use mw_stream::SlotMap;
use mw_world::{BlockRegistry, ChunkPos, Coord, Face, Registry};
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use std::sync::Arc;

mod surface;

/// 避开巨型建筑、前沿地标和自然小村的编号段。
const ID: SpaceId = SpaceId((3 << 30) + (3 << 28));
/// 水平取样随相机分段更新，留一段余量防止边缘随视点移动。
const RECENTER: Coord = 64;
const MAX_REACH: Coord = 768;

#[derive(Clone, Copy)]
struct Window {
    center: [Coord; 2],
    radius: Coord,
}

impl Window {
    fn covers(self, next: Self) -> bool {
        self.radius >= next.radius
            && (0..2).all(|axis| (self.center[axis] - next.center[axis]).abs() < RECENTER)
    }
}

struct BridgeMesh {
    relief: Relief,
    min: DVec3,
    max: DVec3,
}

fn build(
    terrain: &FarTerrain,
    window: Window,
    registry: &Registry,
    slots: &SlotMap,
) -> Option<BridgeMesh> {
    let radius = window.radius + RECENTER;
    let mut min = DVec3::splat(f64::INFINITY);
    let mut max = DVec3::splat(f64::NEG_INFINITY);
    let columns = terrain.bridge_columns(
        window.center.map(|c| c - radius),
        window.center.map(|c| c + radius),
    );
    let spans = columns.into_iter().filter_map(|(bottom, top, material)| {
        let name = terrain.name(material);
        let block = registry.def(registry.lookup(name)?)?;
        if !block.opaque {
            return None;
        }
        min = min.min(DVec3::new(
            bottom.x as f64,
            bottom.y as f64,
            bottom.z as f64,
        ));
        max = max.max(DVec3::new(bottom.x as f64, top as f64, bottom.z as f64) + DVec3::ONE);
        Some((bottom, top, slots(block.textures[Face::PosY as usize])))
    });
    let relief = Relief::new(spans)?;
    Some(BridgeMesh { relief, min, max })
}

/// 当前世界的石桥中景缓存。取样和网格构建在同一个后台任务内完成。
#[derive(Default)]
pub struct ReliefLandmarks {
    world: Option<(i64, u32)>,
    terrain: Option<Arc<FarTerrain>>,
    sampled: Option<Window>,
    pending: Option<(Window, Receiver<Option<BridgeMesh>>)>,
    mesh: Option<BridgeMesh>,
}

impl ReliefLandmarks {
    /// 撤下中景网格、结束对当前窗口的跟踪。
    pub fn withdraw(&mut self) -> Vec<SpaceId> {
        let gone = self.mesh.is_some().then_some(ID);
        *self = Self::default();
        gone.into_iter().collect()
    }

    /// 从眼睛到中景桥体最远边缘的保守距离，供远裁剪面使用。
    pub fn reach(&self, eye: DVec3, sight: f32) -> f32 {
        let Some(mesh) = &self.mesh else {
            return 0.0;
        };
        if eye.distance(eye.clamp(mesh.min, mesh.max)) >= f64::from(sight) {
            return 0.0;
        }
        (eye - mesh.min)
            .abs()
            .max((eye - mesh.max).abs())
            .length()
            .min(f64::from(sight)) as f32
    }

    /// 推进当前帧的中景画面，已上屏的真区块由 `drawn` 标识。
    pub fn paint(
        &mut self,
        world: Option<(i64, u32)>,
        eye: DVec3,
        sight: f32,
        registry: Option<&Arc<Registry>>,
        slots: Option<&SlotMap>,
        drawn: impl Fn(ChunkPos) -> bool,
    ) -> LandmarkUpdate {
        let mut update = LandmarkUpdate::default();
        let world = world.filter(|&(_, version)| version == 2);
        if self.world != world {
            update.gone = self.withdraw();
            self.world = world;
        }
        let (Some((seed, version)), Some(registry), Some(slots)) = (world, registry, slots) else {
            return update;
        };
        if sight <= 0.0 {
            return update;
        }
        let window = Window {
            center: [eye.x.floor() as Coord, eye.z.floor() as Coord],
            radius: (sight.ceil() as Coord).min(MAX_REACH),
        };
        if let Some((pending, ready)) = &self.pending {
            match ready.try_recv() {
                Ok(mesh) => {
                    if pending.covers(window) {
                        if self.mesh.is_some() {
                            update.gone.push(ID);
                        }
                        self.mesh = mesh;
                        self.sampled = Some(*pending);
                    }
                    self.pending = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.sampled = Some(*pending);
                    self.pending = None;
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if self.pending.is_none() && !self.sampled.is_some_and(|old| old.covers(window)) {
            self.sampled = Some(window);
            if self.terrain.is_none() {
                self.terrain = FarTerrain::new(seed, false, version).map(Arc::new);
            }
            if let Some(terrain) = self.terrain.clone() {
                let (send, ready) = sync_channel(1);
                let registry = Arc::clone(registry);
                let slots = Arc::clone(slots);
                let job = move || drop(send.send(build(&terrain, window, &registry, &slots)));
                match std::thread::Builder::new()
                    .name("relief-mesh".into())
                    .spawn(job)
                {
                    Ok(_) => self.pending = Some((window, ready)),
                    Err(err) => eprintln!("中景石桥线程起不来：{err}"),
                }
            }
        }
        if let Some(mesh) = &mut self.mesh {
            update.draws.push(mesh.relief.draw(ID, drawn));
        }
        update
    }
}
