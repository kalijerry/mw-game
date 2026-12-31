//! 远端只读投影。生物、掉落分别用独立编号空间，表现插值不改权威位姿。
use crate::remote::{by_id::ById, parked};
pub use crate::remote_deaths::RemoteActor;
pub use crate::remote_drops::RemoteDrop;
use crate::remote_drops::{replace_chunk_drops, RemoteDropEntry};
use crate::VoxelGame;
use mw_mod_drops::ItemDrop;
use mw_runtime::{ActorPose, ActorRecord};
use mw_scene::voxel::actors::{ActorMotion, ActorRenderInstance};
use mw_world::{environment::Environment, BlockId, BlockPos, Chunk, ChunkPos, Coord, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};
mod apply_remote_scene_for_box;

/// 服务端发来的生物、掉落和窗口内容。
#[derive(Default)]
pub(crate) struct RemoteLife {
    pub(crate) records: BTreeMap<u64, ActorRecord>,
    /// 按编号从小到大。
    pub(crate) motions: Vec<ActorMotion>,
    /// 工程单位，只画不参与碰撞和点选。
    pub(crate) crew: crate::remote::crew::Units,
    /// 各远端生物最近见到的受伤序号，用于检测新伤害并与本地近战预测去重。
    hurt_seqs: BTreeMap<u64, u16>,
    pub(crate) down_actors: BTreeSet<u64>,
    /// 纯底座生态生物元数据（幼体缩放、停长、剪毛/毛色、命名牌、拴绳）。
    pub(crate) eco_meta: BTreeMap<u64, crate::remote_ecology::RemoteEcoMeta>,
    pub(crate) deaths: crate::remote_deaths::RemoteDeaths,
    pub(crate) drops: BTreeMap<u64, (ChunkPos, u64, ItemDrop)>,
    /// 扩展元数据表（空间、参考系、局部坐标与采样时刻），与 `drops` 同键同生命周期。
    pub(crate) drop_meta: BTreeMap<u64, RemoteDropEntry>,
    /// 已见到或已移除的掉落物最高版本，防止乱序旧区块帧复活已移除物品。
    pub(crate) drop_high_water: BTreeMap<u64, u64>,
    pub(crate) drop_feed_active: bool,
    pub(crate) drop_tracker: crate::drop_smooth::DropTracker,
    /// 只保留最后一扇窗口的权威副本，撤权或换维时清空。
    pub(crate) chest: Option<(BlockPos, BlockId, crate::chests::SharedChest)>,
    /// 熔炉窗口同理；本机没有模拟，窗口读写这份。
    pub(crate) furnace: Option<(BlockPos, crate::furnaces::SharedFurnace)>,
    /// 准星指着的东西向服务端问到了哪一步。
    pub(crate) looked: crate::look_remote::Looked,
    /// 全局发布号，合并同一轮场景差量和在线列表带来的吸物箱通知。
    vacuum_revision: u64,
    scenes: BTreeMap<ChunkPos, u64>,
    /// 各区块下发的大型设备景象。
    pub(crate) spectacles: BTreeMap<ChunkPos, Vec<mw_world::spectacle::Spectacle>>,
    /// 各区块下发的钓鱼浮漂实体。
    pub(crate) bobbers: BTreeMap<ChunkPos, Vec<crate::fishing_view::BobberView>>,
    pub(crate) bobber_fx: crate::fishing_view::BobberFxState,
    revision: u64,
    serial: u64,
    alpha: f32,
    /// 位置被服务端改过以后，镜头还差多少没跟上。
    pub(crate) slip: crate::remote::redo::Slip,
    /// 服务端最近回来的管里在途货、机器进出面和搬运车。
    #[cfg(feature = "factory")]
    pub(crate) marks: mw_factory_host::WorkshopMarks,
    /// 认控制器方块用的蓝图表，第一次空手右键时建。
    #[cfg(feature = "factory")]
    pub(crate) controllers: Option<Option<mw_mod_structure::StructureSite>>,
    /// 这份在途货收到的时刻，插值用。
    #[cfg(feature = "factory")]
    pub(crate) marks_at: Option<std::time::Instant>,
}
impl RemoteLife {
    pub(crate) fn instances(
        &self,
        alpha: f32,
        keep: impl Fn(&ActorMotion) -> bool,
    ) -> Vec<ActorRenderInstance> {
        let kept = self.motions.iter().filter(|m| keep(m));
        kept.map(|m| m.shown(alpha)).collect()
    }
    /// 把一只直接摆到 `pose`，不插值。
    pub(crate) fn put(&mut self, id: u64, pose: ActorPose) {
        self.records.entry(id).and_modify(|r| r.pose = pose);
        for m in self.motions.iter_mut().filter(|m| m.id == id) {
            let at = pose.pos_mm.map(|v| v);
            (m.prev_pos_mm, m.curr_pos_mm) = (at, at);
            (m.prev_yaw_mdeg, m.curr_yaw_mdeg) = (pose.yaw_mdeg, pose.yaw_mdeg);
        }
    }
    /// 上次与这次位姿之间走到了几成。
    pub(crate) fn blend(&self) -> f32 {
        self.alpha
    }
    pub(crate) fn interpolate(&mut self, dt: f32) -> f32 {
        self.alpha = (self.alpha + dt.max(0.) * 4.).min(1.);
        self.alpha
    }
}
pub(crate) fn chunk<T: Into<i64>>(mm: [T; 3]) -> ChunkPos {
    let side = 1000 * i64::from(CHUNK_SIZE);
    let [x, y, z] = mm.map(|v| v.into().div_euclid(side) as Coord);
    ChunkPos::new(x, y, z)
}

impl VoxelGame {
    /// 更新完整可见生物集合和环境。只在本次连接的递增序号下安装。
    pub fn apply_remote_wildlife(
        &mut self,
        serial: u64,
        revision: u64,
        env: Environment,
        actors: impl IntoIterator<Item = RemoteActor>,
    ) {
        let Some(state) = &mut self.remote_life else {
            return;
        };
        if serial <= state.serial {
            return;
        }
        state.serial = serial;
        if revision > state.revision {
            self.env.env = env;
            state.revision = revision;
        }
        let previous = std::mem::take(&mut state.records);
        let prev_alpha = state.alpha;
        let prev_motions = std::mem::take(&mut state.motions);
        let prev_hurt = std::mem::take(&mut state.hurt_seqs);
        let prev_down = std::mem::take(&mut state.down_actors);
        state.alpha = 0.;
        let last = (&previous, &prev_hurt, &prev_down);
        state.crew.begin();
        let mut told = parked::with_ridden(&mut self.vehicles, last, &self.dim.actors, actors);
        // 新旧两份都按编号排好，并排走一遍就能对上，不用逐只查表。
        told.sort_by_key(|a| a.id);
        let mut old_records = ById::new(previous.values(), |r: &&ActorRecord| r.id);
        let mut old_motions = ById::new(prev_motions.iter(), |m: &&ActorMotion| m.id);
        let mut records = Vec::with_capacity(told.len());
        let mut hurt = Vec::with_capacity(told.len());
        state.motions.reserve(told.len());
        for mut a in told {
            parked::hold(&mut self.vehicles.parked, &mut a);
            if state.crew.take(&a) {
                continue;
            }
            let Some(kind) = self.dim.actors.kind_table().handle(&a.kind) else {
                continue;
            };
            let Some(spec) = self.dim.actors.spec(kind) else {
                continue;
            };
            hurt.push((a.id, a.hurt_seq));
            if a.down {
                state.down_actors.insert(a.id);
            }
            let pose = ActorPose {
                pos_mm: a.pos_mm,
                vel_mm_s: a.vel_mm_s,
                yaw_mdeg: a.yaw_mdeg,
            };
            let old = old_records.seek(a.id);
            let prev_pos_mm = match old_motions.seek(a.id) {
                Some(m) if prev_alpha < 1.0 => std::array::from_fn(|i| {
                    let from = m.prev_pos_mm[i];
                    let to = m.curr_pos_mm[i];
                    let step = ((i128::from(to) - i128::from(from)) as f64 * f64::from(prev_alpha))
                        .round() as i128;
                    (i128::from(from) + step).clamp(i128::from(i64::MIN), i128::from(i64::MAX))
                        as i64
                }),
                _ => old
                    .map_or(pose.pos_mm, |old| old.pose.pos_mm)
                    .map(i64::from),
            };
            let prev_yaw_mdeg = old.map_or(pose.yaw_mdeg, |old| old.pose.yaw_mdeg);
            records.push((
                a.id,
                ActorRecord {
                    id: a.id,
                    kind,
                    pose,
                    residency: spec.residency,
                    next_turn_ms: u64::MAX,
                },
            ));
            let (half_width_mm, height_mm) = if state.eco_meta.get(&a.id).is_some_and(|e| e.is_baby)
            {
                crate::remote_ecology::baby_dimensions(spec)
            } else {
                (spec.half_width_mm, spec.height_mm)
            };
            state.motions.push(ActorMotion {
                id: a.id,
                kind_name: a.kind,
                prev_pos_mm,
                curr_pos_mm: a.pos_mm.map(i64::from),
                prev_yaw_mdeg,
                curr_yaw_mdeg: a.yaw_mdeg,
                vel_mm_s: a.vel_mm_s,
                half_width_mm,
                height_mm,
            });
        }
        state.records = records.into_iter().collect();
        state.hurt_seqs = hurt.into_iter().collect();
        state
            .eco_meta
            .retain(|id, _| state.records.contains_key(id));
        let next_hurt = &state.hurt_seqs;
        let records = &state.records;
        self.dim
            .actors
            .motions
            .sync_remote_hurt(&prev_hurt, next_hurt, |id| {
                records
                    .get(&id)
                    .map(|r| r.pose.pos_mm.map(|v| v as f64 / 1_000.0))
            });
        state
            .deaths
            .remember_missing(previous, records, &self.dim.actors);
    }
    /// 在一次帧边界同时替换地形和所属掉落。旧区块清空不能误删已经迁出的物品。
    pub fn apply_remote_scene(
        &mut self,
        pos: ChunkPos,
        revision: u64,
        terrain: Chunk,
        drops: impl IntoIterator<Item = RemoteDrop>,
    ) {
        self.apply_remote_scene_for_box(pos, revision, terrain, drops, None);
    }
}
