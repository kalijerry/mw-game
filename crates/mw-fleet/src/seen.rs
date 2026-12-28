//! 服务端告诉客户端的载具样子。字节格式归联机层，这里只有内容。
use crate::gauge::Gauge;
use crate::heading::Heading;
use crate::telemetry::TelemetryView;
use mw_motion::Pose;
use mw_world::Coord;

/// 客户端问服务端周围有哪些载具时带上的。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VehicleAsk {
    /// 手里已有的载具编号和方块修订，没变的不用再发方块。
    pub known: Vec<(u32, u64)>,
    /// 整船方块还在分批取的。
    pub loading: Vec<Loading>,
}

/// 整船方块取到哪了。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Loading {
    /// 载具编号。
    pub key: u32,
    /// 第一批时的修订。取完后手里算这一版，之后改过的再按变化补。
    pub base: u64,
    /// 已经收到的最后一格。
    pub after: [Coord; 3],
}

/// 玩家周围的载具。没列出来的就是没了，或走远了。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VehicleFrame {
    /// 姿态对应的游戏时间，毫秒。
    pub now_ms: u64,
    /// 在哪个维度。换维度时迟到的一份靠它认出来。
    pub dim: String,
    /// 自己正在开哪辆。
    pub driving: Option<u32>,
    /// 自己开的那辆的对接和用电状况；没在开就是空的。
    pub gauge: Gauge,
    /// 上一条载具命令为什么没成。
    pub told: Option<String>,
    /// 由近到远。
    pub vehicles: Vec<VehicleView>,
    /// 站在载具和大环上的生物与小载具。
    pub riders: Vec<RiderView>,
    /// 附着空间（大环/载具）内正在按真实物理下落的重力方块快照。
    pub space_falls: Vec<SpaceFallView>,
    /// 本帧携载的权威装甲量化增量或全量快照（完好载具不产生条目）。
    pub armor_deltas: Vec<ArmorDeltaView>,
}

/// 单辆载具的权威量化装甲增量或全量快照（紧凑字节流来自 `mw-armor::codec`）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArmorDeltaView {
    /// 载具空间编号。
    pub key: u32,
    /// 权威同步修订号（与 `payload` 内 `ArmorDelta::rev` 一致）。
    pub rev: u64,
    /// 是否为全量替换快照（新加入客户端衔接增量流或拆分重建时为 `true`）。
    pub is_full: bool,
    /// `mw_armor::codec::encode_delta` 编码的紧凑小端字节流。
    pub payload: Vec<u8>,
}

/// 附着空间内一个正在下落的重力方块体（宿主空间局部坐标，供客户端插值绘制）。
#[derive(Clone, Debug, PartialEq)]
pub struct SpaceFallView {
    /// 当前维度内唯一编号。
    pub id: u64,
    /// 所属附着空间编号（大环或有核心载具）。
    pub host: u32,
    /// 下落体原点在宿主空间内的局部坐标。
    pub pos: [f64; 3],
    /// 下落体在宿主空间内的局部速度（格/秒）。
    pub vel: [f64; 3],
    /// 组成该下落体的方块偏移与方块名。
    pub cells: Vec<([i32; 3], String)>,
}

/// 一只生物站在哪个空间的哪里。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiderView {
    /// 生物编号。
    pub id: u64,
    /// 空间编号。
    pub space: u32,
    /// 脚底，那里的格子坐标。
    pub at: [f32; 3],
    /// 那里的朝向，千分之一度。
    pub yaw_mdeg: i32,
}

/// 一辆载具此刻的样子。
#[derive(Clone, Debug, PartialEq)]
pub struct VehicleView {
    /// 编号，在所在维度里不重复。
    pub key: u32,
    /// 方块的修订。
    pub revision: u64,
    /// 核心在载具的哪一格；撞断下来的部分没有。
    pub core: Option<[Coord; 3]>,
    /// 车头朝向，载具坐标。
    pub heading: Heading,
    /// 谁在开。
    pub driver: Option<u64>,
    /// 油门、转向、升降，各 -1 到 1。只用来画轮子和桨。
    pub levers: [f32; 3],
    /// 姿态和速度。
    pub pose: Pose,
    /// 方块的变化或整船的一段；手里那份没过时、或这次装不下时不带。
    pub blocks: Option<BlockUpdate>,
    /// 服务端权威遥测与五大物理中心快照（紧凑编码，可选）。
    pub telemetry: Option<TelemetryView>,
}

/// 这次带给客户端的方块。
#[derive(Clone, Debug, PartialEq)]
pub enum BlockUpdate {
    /// 整船的一段，按坐标升序。
    Page {
        /// 第一段时的修订，各段相同。
        base: u64,
        /// 接在哪一格后面；第一段没有。
        after: Option<[Coord; 3]>,
        /// 到这一段就全了。
        last: bool,
        /// 这一段的格子。
        blocks: VehicleBlocks,
    },
    /// 某一版以来变过的格子，拆掉的记成空气。
    Changes {
        /// 从哪一版起。
        since: u64,
        /// 变过的格子现在是什么。
        blocks: VehicleBlocks,
    },
}

impl BlockUpdate {
    /// 一段就带齐的整船，收下后是第 `revision` 版。
    #[must_use]
    pub fn whole(revision: u64, blocks: VehicleBlocks) -> Self {
        Self::Page {
            base: revision,
            after: None,
            last: true,
            blocks,
        }
    }

    /// 带来的格子。
    #[must_use]
    pub fn blocks(&self) -> &VehicleBlocks {
        match self {
            Self::Page { blocks, .. } | Self::Changes { blocks, .. } => blocks,
        }
    }
}

/// 一些方块。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VehicleBlocks {
    /// 用到的方块名。
    pub names: Vec<String>,
    /// 位置，和它在 `names` 里的序号。
    pub cells: Vec<([Coord; 3], u16)>,
}

/// 站在载具或大环上挖一格或放一格的请求，坐标都是那里自己的格子。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeckEdit {
    /// 载具编号。
    pub space: u32,
    /// 被点的格子；放的时候，新方块在它的 `face` 面外。
    pub pos: [Coord; 3],
    /// 命中面：0 为 +x，1 为 -x，2 为 +y，3 为 -y，4 为 +z，5 为 -z。挖的时候 6 表示不要掉落。
    pub face: u8,
    /// 放的时候用哪只手（0 主手、1 副手）和放置环境编码，挖的时候没有。
    pub put: Option<(u8, u8)>,
}
