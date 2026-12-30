//! 来自服务端的只读事件与客户端预测标识。
use super::*;
use mw_world::Coord;

/// 入队前分配，只在本次本地会话中使用，与远端操作号分开。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PredictionId(pub NonZeroU64);

/// 只有前两种失败可删除对应的画面预测。结果未知须等权威快照。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandFailure {
    /// 从未发出或绑定远端操作号。
    NotSent,
    /// 服务器已封存原号、原业务体，确认没有执行。
    NotExecuted,
    /// 不能从传输状态或当前方块推断是否执行。
    Unknown,
}

/// 由后台联机工作线程发回主线程的钓鱼浮漂快照。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SceneBobber {
    /// 服务端实体编号。
    pub id: u64,
    /// 抛竿玩家编号。
    pub owner: u64,
    /// 浮漂 64 位毫米坐标。
    pub pos_mm: [Coord; 3],
    /// 速度（毫米每秒）。
    pub vel_mm_s: [i32; 3],
    /// 当前阶段（0 飞行，1 漂浮，2 水花轨迹，3 咬钩）。
    pub state: u8,
    /// 咬钩时刻（游戏毫秒）。
    pub bite_at_ms: u64,
    /// 水花轨迹来向种子。
    pub trail_seed: u64,
    /// 是否位于 5×4×5 露天开放水域。
    pub open_water: bool,
}

/// 由后台联机工作线程发回主线程的事件。
#[derive(Clone, Debug)]
pub enum SessionEvent {
    /// 进服前玩法包清单与底座版本握手通过。
    HandshakeAccepted {
        /// 完成握手的加密传输协议。
        transport: Transport,
        /// 服务端权威必需玩法包清单。
        requirements: PackRequirements,
    },
    /// 进服前玩法包清单或底座版本不匹配，已拒绝进入世界。
    HandshakeRejected {
        /// 结构化拒绝原因。
        mismatch: RequirementMismatch,
        /// 服务端权威必需玩法包清单。
        server: PackRequirements,
    },
    /// 服务端广播的聊天消息。
    ChatMessage {
        /// 服务端单调递增的消息序号。
        seq: u64,
        /// 发送者已验玩家编号。
        sender: PlayerId,
        /// 消息类别（发言/动作/系统）。
        kind: ChatKind,
        /// UTF-8 消息正文。
        text: String,
    },
    /// 服务端聊天发送被拒绝。
    ChatErr {
        /// 失败原因说明。
        error: String,
    },
    /// 服务端斜杠命令执行回执。
    ServerCommandResult {
        /// 幂等操作编号。
        op: OpId,
        /// 是否成功被服务端受理（含受控待交接）。
        ok: bool,
        /// 相关修订号或序号。
        revision: u64,
        /// 服务端返回的结果说明。
        message: String,
    },
    /// 连接状态发生变更。
    StateChanged(SessionState),
    /// 本次入场的脚底中心位置，尚需等待碰撞快照。
    Spawn {
        /// 经服务端授权的世界坐标。
        feet: [f64; 3],
    },
    /// 远端区块快照或增量更新已到达。
    ChunkUpdated {
        /// 区块坐标。
        pos: ChunkPos,
        /// 服务端发布的场景修订号。
        revision: u64,
        /// 最新权威区块数据。
        chunk: Chunk,
        /// 与地形同一发布版本的完整可见掉落集合。
        drops: Vec<SceneDrop>,
        /// 本区块下发的大型设备景象。
        spectacles: Vec<mw_world::spectacle::Spectacle>,
    },
    /// 某个区块当前可见的钓鱼浮漂（空列表表示该区块已清空）。
    Bobbers {
        /// 区块坐标。
        pos: ChunkPos,
        /// 当前区块内全部浮漂。
        bobbers: Vec<SceneBobber>,
    },
    /// 可见生物和权威环境。
    Wildlife(WildlifeView),
    /// 可见区块内的近期击杀 `(seq, actor_id)`，用于客户端区分死亡与卸载。
    ActorDeaths(Vec<(u64, u64)>),
    /// 本人眼里的村庄（村民记录与工分）的编码，视野里有村民时随生物一起取。
    Village(Vec<u8>),
    /// 本人的路标（`mw_mod_waypoints::WaypointsSnapshot` 的字节，记为 1 号玩家），变了才发。
    Waypoints(Vec<u8>),
    /// 底座四幕主线只读 HUD 快照与通关汇总（来自 `MWM2` 查询）。
    Mainline {
        /// 只读主线进度与首领状态快照。
        snapshot: MainlineHudSnapshot,
        /// 已通关时的结算汇总。
        summary: Option<MainlineVictorySummary>,
    },
    /// 附近已点燃炸药的引信进度：方块坐标（64 位 `Coord`）与剩余游戏毫秒，按先到期排序。
    Fuses(Vec<([Coord; 3], u64)>),
    /// 周围的载具，每秒约二十次。
    Vehicles(mw_network::authority::VehicleFrame),
    /// 附近的权威炮塔、在飞炮弹和近期落点。
    Guns(mw_network::authority::GunFrame),
    /// 轻量掉落物同步帧（`MWD2`），活跃 20 Hz / 静止且通知正常时 0 Hz。
    Drops(DropFrame),
    /// 自己开的载具走完哪一步时在哪，和按键送到得早不早。
    Helm(mw_network::authority::HelmTell),
    /// 上一份名单里各台机器的主格和状态，见 [`crate::NetSession::ask_motions`]。
    Motions(Vec<([Coord; 3], mw_network::authority::Sight)>),
    /// 玩家附近管里的货、机器进出面和厂房搬运车，每次都是完整的一份。
    PipeCargo(mw_network::authority::WorkshopMarks),
    /// 一座会动的大环的方块：第一次是全部，先于提到它的 [`Self::Decks`] 到达；以后只有变了的。
    DeckBlocks {
        /// 环的编号，当前维度内唯一。
        space: u32,
        /// 整份或一部分。
        change: mw_network::authority::DeckChange,
    },
    /// 附近的大环和成形的熔星炉，每次都是完整的一份。
    Decks {
        /// 清单，带服务端当时的游戏时间。
        list: mw_network::authority::DeckList,
        /// 清单到达的时刻。
        received: std::time::Instant,
    },
    /// 清空整片旧场景。逐块撤销可能跨帧，立即停止使用旧的碰撞和交互状态。
    SceneClearing,
    /// 区块撤权或卸载，丢弃对应的本地显示。
    ChunkRevoked {
        /// 失效的场景坐标。
        pos: ChunkPos,
    },
    /// 本轮的完整可见集合和必要时的本地位置纠正。
    Presence {
        /// 本机的路确认到第几步、第几次校正。会话内部用它得出 `correction`。
        settled: (u64, u32),
        /// 服务端承认的本机位姿，落后本机约一个往返。
        own: PlayerPose,
        /// 服务端改了本机位置时该怎么走，未发生纠正时为空。
        correction: Option<crate::Correction>,
        /// 这次纠正是走路被拦下时，服务端给的规则和数值。
        why: Option<mw_network::authority::Pull>,
        /// 仅含其他玩家，按稳定编号升序排列。
        players: Vec<VisiblePlayer>,
        /// 收包时刻，用于拒绝已过期的队列内容。
        received: std::time::Instant,
    },
    /// 看得见的其他玩家手里拿着什么：完整名单，变化时才有。
    Held(mw_network::authority::HeldList),
    /// 看得见的其他玩家身上穿着什么盔甲：完整名单，变化时才有。
    Armor(mw_network::authority::ArmorList),
    /// 看得见的其他玩家正在挖掘的方块与裂纹阶段：完整名单，变化时才有。
    Dig(mw_network::authority::DigList),
    /// 方位指示条游戏规则开关与服务端隐匿名单，变化时才有。
    Locator(mw_network::authority::LocatorState),
    /// 权威端换维或推进 `dim_epoch`；工作线程已清空旧缓存，主线程据此重置加载与渲染。
    DimensionChanged {
        /// 新的维度与代次。
        scope: DimScope,
    },
    /// 在线玩家列表刷新。
    Roster {
        /// 服务端当前发布的场景修订号。
        revision: u64,
        /// 当前活跃玩家列表。
        players: Vec<PlayerInfo>,
        /// 和 `players` 对应的玩家名，没有名字的是空串。
        names: Vec<String>,
    },
    /// 服务端权威背包。只在玩家修订变化时发出，字节用 `mw_player_store::decode_inv` 解码。
    Inventory {
        /// 玩家私有状态修订，背包命令的 `expect_rev` 用它。
        revision: u64,
        /// 背包属于创造模式。
        creative: bool,
        /// 背包的稳定编码。
        data: Vec<u8>,
    },
    /// 本人的历练与铭刻候选数值，随背包一起发。
    Progress(mw_network::authority::EnchantProgress),
    /// 本玩家死亡。序号由服务端体征域给出，同一序号只发一次。
    Died {
        /// 死亡序号，自 1 起严格递增。
        seq: u64,
        /// 遗物箱的方块坐标；没有箱子（背包为空或物品散落在地）时为空。
        relic: Option<[Coord; 3]>,
        /// 移入遗物箱或散落的物品总数。
        moved: u32,
        /// 致死来源。
        cause: mw_network::authority::DeathCause,
    },
    /// 本玩家的体征与饮食，变化时发。首行 `生命 氧气毫秒`，其余是饮食记录。
    Vitals {
        /// 文本。
        text: String,
    },
    /// 服务端按触达范围与锁权限汇总的附近可用箱子物品总量（稳定物品键升序）。
    NearbyStock(Vec<(String, u32)>),
    /// 容器内容查询的结果。字节是 `chests` v3 编码，用 `mw_mod_containers::Containers::decode` 解码。
    ChestContents {
        /// 查询的容器方块坐标。
        pos: [Coord; 3],
        /// 该坐标的容器修订，`Container` 命令的 `expect_rev` 用它。
        revision: u64,
        /// 容器内容；该坐标没有容器时为空。
        data: Option<Vec<u8>>,
    },
    /// 容器内容查询失败：被拒（未授权区块等）、超时或连接中断。可稍后重新查询。
    ChestQueryFailed {
        /// 查询的容器方块坐标。
        pos: [Coord; 3],
        /// 错误说明。
        error: String,
    },
    /// 机器窗口查询的结果。字节用 `mw_factory_host::MachineWindow::decode` 解码。
    MachineContents {
        /// 查询的机器方块坐标。
        pos: [Coord; 3],
        /// 工厂域修订，`Factory` 命令的 `expect_rev` 用它。
        revision: u64,
        /// 窗口内容；该坐标没有机器时为空。
        data: Option<Vec<u8>>,
    },
    /// 机器窗口查询失败：被拒、超时或连接中断。可稍后重新查询。
    MachineQueryFailed {
        /// 查询的机器方块坐标。
        pos: [Coord; 3],
        /// 错误说明。
        error: String,
    },
    /// 库网终端查询的结果；那里不是能用的终端时内容为空。
    VaultContents {
        /// 查询的终端坐标。
        pos: [Coord; 3],
        /// 终端内容。
        view: Option<mw_network::authority::TerminalView>,
    },
    /// 库网终端查询失败。
    VaultQueryFailed {
        /// 查询的终端坐标。
        pos: [Coord; 3],
        /// 错误说明。
        error: String,
    },
    /// 任务书的最新状态。
    Quests(Box<mw_network::authority::QuestSnapshot>),
    /// 任务书上的一个操作没做成。
    QuestFailed(String),
    /// 权威命令已确认生效。
    CommandAck {
        /// 这次发出的预测。
        prediction: PredictionId,
        /// 幂等操作编号。
        op: OpId,
        /// 服务端返回的回执。
        receipt: CommandReceipt,
    },
    /// 权威命令被拒绝，或回执过期、执行结果无法确认。
    CommandErr {
        /// 对应的本地预测。
        prediction: PredictionId,
        /// 仅已编码且已绑定的写请求有操作号。
        op: Option<OpId>,
        /// 有类型的业务结论。
        failure: CommandFailure,
        /// 错误说明。
        error: String,
        /// 服务端给出的拒绝规则与数值；只有查到“未执行”时才有。
        refusal: Option<mw_network::authority::Refusal>,
    },
}
