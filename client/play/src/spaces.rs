//! 附着空间的接线：保管大环，按游戏时间算出它转到哪，让玩家走上去、在上面挖放。
//!
//! 规则在 `mw-space-walk`，方块存放在 `mw-space-store`，姿态在 `mw-motion`。玩家在空间里时，
//! 走路用格子坐标；一帧的其余部分（区块流、拾取、界面）看到的是换回主世界的坐标。
//!
//! 载具也在这里，见 `fleet`：单机的姿态由 `mw-fleet` 的物理给出，联机的由服务端给。联机的大环见 `remote`。

mod aim;
mod armor_build;
mod armor_draw;
mod bodies;
mod draw;
mod edit;
mod fall;
mod fleet;
#[cfg(feature = "factory")]
mod forge;
mod frontier_landmarks;
mod hamlet_landmarks;
#[cfg(feature = "factory")]
mod landmark;
mod look;
mod machines;
mod passengers;
mod persist;
mod remote;
mod ring;
#[cfg(feature = "factory")]
mod rotors;
mod shell;
mod sound;
mod stance;
mod walk;

pub use aim::SpaceAim;
pub use armor_build::{
    ArmorLinkKind, ArmorPlacementPreview, ArmorStripDir, FieldRepairKind, FieldRepairPlan,
};
pub use armor_draw::{ArmorFxCue, ArmorFxKind};
pub use draw::{SpaceDraws, SpaceFrame};
pub(crate) use fleet::DeckFeet;
pub use fleet::{
    preset::PRESETS, vehicle_blueprints, BlueprintKind, BlueprintPartView, BlueprintView,
    CenterKind, CenterPoint, Craft, Dash, DashAttitude, DashHint, DashTelemetry, DeckPose,
    FleetEntryView, Gauge, VehicleCenterMarks,
};
pub use remote::RemoteDecks;
pub use ring::{RingPlan, RingReadout, RingSpinMode};
pub use sound::{SpaceBlockAction, SpaceBlockCue};
pub use stance::Stance;
pub(crate) use walk::Loaded;

use crate::game::VoxelGame;
use mw_motion::{Quat, Rig, SpaceId, Time};
use mw_player::Carried;
use mw_space::{Grid, Hold, Placed};
use mw_space_store::{SaveLedger, SpaceKey, Spaces};
use mw_space_walk::{ring_shape_of, Footing, Nearby, Rider, Ring};
use mw_world::{BlockId, BlockPos, ChunkPos, Registry};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// 跳离载具甲板这么高以内还算在车上，格。跳起来时不会被甩在后面。
const DECK: f64 = 3.0;

/// 玩家在空间里时的两份坐标与接触/姿态标记。
#[derive(Clone, Copy, Debug)]
struct Stash {
    /// 格子坐标。
    inner: Carried,
    /// 上一帧交给其余部分的主世界坐标。读档后的第一帧还没有。
    shown: Option<Carried>,
    /// 是否着地受压支撑。
    on_ground: bool,
    /// 是否处于蹲伏姿态。
    crouching: bool,
}

/// 画面从哪里看、看得到多远，每帧由渲染那一侧给出。
#[derive(Clone, Copy, Debug, Default)]
struct Outlook {
    eye: glam::DVec3,
    /// 雾在这么远处满，格。
    sight: f32,
}

/// 一个维度里的全部附着空间，以及玩家在哪个上面。
#[derive(Default)]
pub(crate) struct SpaceHost {
    spaces: Spaces,
    ledger: SaveLedger,
    registry: Option<Arc<Registry>>,
    rings: BTreeMap<SpaceKey, Ring>,
    rig: Rig,
    ids: BTreeMap<SpaceKey, SpaceId>,
    /// 属于某座熔星炉的大环。
    owners: BTreeMap<SpaceKey, mw_forge_ring::Owner>,
    /// 显式声明为真空/轨道环境（外部重力为零）的大环。
    vacuum: BTreeSet<SpaceKey>,
    /// 本维度来自统一重力表的外层均匀重力；未显式设置时回退主世界默认重力。
    dim_gravity: Option<mw_physics::UniformGravity>,
    /// 未识别的大环附加行，原样保留以保护未加载玩法包域数据。
    extensions: BTreeMap<SpaceKey, Vec<String>>,
    /// 读档恢复或旧档安全脱困产生的提示。
    notices: Vec<String>,
    /// 控制器拆掉了、还没收走的大环。
    orphans: mw_forge_ring::Orphans,
    /// 上次核对时工厂结构的变化次数，没变就不用再核对。
    #[cfg(feature = "factory")]
    structures_seen: Option<u64>,
    /// 服务端说有的东西，只有远程局才有。
    told: Option<remote::Told>,
    /// 车队。
    yard: Option<fleet::Yard>,
    /// 附着空间内的重力方块物理与渲染宿主。
    fall: fall::FallHost,
    /// 载具和大环上的机器，工厂知道哪些。
    works: fleet::Works,
    painter: draw::Painter,
    outlook: Outlook,
    /// 本维度里建好的双塔天桥，各自的建造原点。
    towers: Vec<BlockPos>,
    /// 第一座巨型建筑出现时才建。
    #[cfg(feature = "factory")]
    landmarks: Option<mw_landmark::Landmarks>,
    /// `"frontier"` 预设的高塔与奇观远景轮廓。
    frontier: frontier_landmarks::FrontierLandmarks,
    /// 默认预设下自然小村的远景轮廓。
    hamlets: hamlet_landmarks::HamletLandmarks,
    looks: look::Looks,
    /// 方块变过、有造型的机器要重数的区块。
    restaged: BTreeSet<(SpaceKey, ChunkPos)>,
    /// 这一帧走路时的游戏时间，毫秒。
    now_ms: u64,
    #[cfg(feature = "factory")]
    rotors: rotors::Rotors,
    rider: Rider,
    stash: Option<Stash>,
    /// 玩家在飞。熔星炉的环对步行的人踩上才算，免得在登环的楼梯上一跳就被吸走。
    flying: bool,
    /// 这一帧瞄准的格子。
    target: Option<aim::Target>,
    /// 这一帧附着空间里产生的挖掘/破坏音效提示。
    block_cue: Option<SpaceBlockCue>,
    /// 这一帧右键打开的载具窗口。
    opened: Option<fleet::Opened>,
    /// 可能有方块已经没了、东西还没还给玩家的口袋。
    strays: bool,
    /// 联机时站在各空间上的生物。
    riders: passengers::Told,
    /// 各向异性装甲叠加层、脏区块斜置变形与爆裂粒子线索宿主。
    armor_draw: armor_draw::ArmorDrawHost,
    /// 建造阶段装甲条带朝向预览与战地应急维修状态。
    armor_build: armor_build::ArmorBuildState,
    /// 这一帧的镜头。
    view: Option<([f64; 3], Quat)>,
    /// 自己的身体怎么站，第三人称、影子和倒影用。
    footing: Footing,
    stance: Option<stance::Stance>,
}

impl SpaceHost {
    /// 全部空间在某一刻的样子。
    fn nearby(&self, now_ms: u64) -> Vec<Nearby<'_>> {
        let now = Time::from_ms(i64::try_from(now_ms).unwrap_or(i64::MAX));
        let rings = self.ids.iter().filter_map(|(&key, &id)| {
            let space = self.spaces.get(key)?;
            let shape = ring_shape_of(space);
            Some(Nearby {
                key,
                space,
                placed: Placed {
                    grid: Grid::Ring(shape),
                    pose: self.rig.pose(id, now)?,
                },
                // 大环不得隔空吸引飞行或未接触实体：飞行时绝不吸附，步行仅在真实接触后留住。
                hold: if self.flying {
                    Hold::Never
                } else {
                    Hold::Touch {
                        leave: shape.field_leave(),
                    }
                },
                priority: 0,
            })
        });
        let fleet = self.yard.as_ref().map(|y| &y.fleet);
        let vehicles = fleet.into_iter().flat_map(|f| {
            f.keys().filter_map(|key| {
                Some(Nearby {
                    key,
                    space: self.spaces.get(key)?,
                    placed: Placed {
                        grid: Grid::Straight,
                        pose: f.shown(key)?,
                    },
                    hold: Hold::Touch { leave: DECK },
                    priority: 1,
                })
            })
        });
        let all = rings.chain(vehicles);
        #[cfg(feature = "factory")]
        let all = all.chain(self.rotors.nearby());
        all.collect()
    }

    /// 这个维度里一个附着空间也没有，玩家也不在哪个上面。
    fn quiet(&self) -> bool {
        let parked = self.yard.as_ref().is_none_or(|y| y.fleet.is_empty());
        #[cfg(feature = "factory")]
        let parked = parked && self.rotors.is_empty();
        self.ids.is_empty() && parked && self.stash.is_none() && self.rider.current().is_none()
    }

    /// 本维度的外层均匀重力配置。
    pub(crate) fn dim_gravity(&self) -> mw_physics::UniformGravity {
        self.dim_gravity
            .unwrap_or_else(mw_physics::UniformGravity::overworld)
    }

    /// 本维度的外层重力加速度向量（格/秒²）。
    pub(crate) fn dim_gravity_accel(&self) -> [f64; 3] {
        mw_physics::GravityField::sample(&self.dim_gravity(), "", [0.0; 3], 0).accel
    }

    /// 同步本维度的统一重力到车队、空间重力方块与当前所在大环。
    pub(crate) fn set_dim_gravity(&mut self, field: mw_physics::UniformGravity) {
        self.dim_gravity = Some(field);
        if let Some(yard) = self.yard.as_mut() {
            yard.fleet.set_gravity_field(field);
        }
        self.fall.wake_all(&self.spaces);
        if let Some(key) = self.rider.current() {
            if self.rings.contains_key(&key) {
                let ext_g = self.ring_external_gravity(key);
                self.rider.set_external_gravity(ext_g);
            }
        }
    }

    /// 读取本维度车队求解器当前的重力样本。
    pub(crate) fn fleet_gravity_sample(
        &self,
        at: [f64; 3],
        time_ms: u64,
    ) -> Option<mw_physics::GravitySample> {
        Some(self.yard.as_ref()?.fleet.gravity_sample(at, time_ms))
    }
}

impl VoxelGame {
    /// 玩家脚下的附着空间，以及在它格子里的脚底位置。
    pub fn on_space(&self) -> Option<(SpaceKey, glam::DVec3)> {
        let host = &self.dim.spaces;
        Some((host.rider.current()?, host.stash?.inner.pos))
    }

    /// 附着空间里一格的方块。
    pub fn space_block(&self, key: SpaceKey, p: BlockPos) -> Option<BlockId> {
        Some(self.dim.spaces.spaces.get(key)?.get(p))
    }

    /// 玩家在当前附着空间中的完整运动状态（局部坐标、速度与朝向）。
    #[must_use]
    pub fn on_space_motion(&self) -> Option<(SpaceKey, Carried)> {
        let host = &self.dim.spaces;
        Some((host.rider.current()?, host.stash?.inner))
    }

    /// 取走附着空间读档或旧档脱困保护生成的提示。
    pub fn take_space_notices(&mut self) -> Vec<String> {
        self.dim.spaces.take_notices()
    }
}
