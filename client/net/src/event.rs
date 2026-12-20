//! 来自服务端的只读事件与客户端预测标识。
use super::*;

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

/// 由后台联机工作线程发回主线程的事件。
#[derive(Clone, Debug)]
pub enum SessionEvent {
    /// 经游标去重的公开发言与本人的可选命令结论。
    Chat {
        /// 按服务端广播顺序排列的发言。
        lines: Vec<ChatLine>,
        /// 命令反馈或发言失败。普通发言回显只走公开广播。
        status: Option<ChatStatus>,
    },
    /// 连接状态发生变更。
    StateChanged(SessionState),
    /// 本次入场的脚底中心位置，尚需等待碰撞快照。
    Spawn {
        /// 经服务端授权的世界坐标。
        feet: [f32; 3],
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
    },
    /// 可见生物和权威环境。
    Wildlife(WildlifeView),
    /// 区块撤权或卸载，丢弃对应的本地显示。
    ChunkRevoked {
        /// 失效的场景坐标。
        pos: ChunkPos,
    },
    /// 本轮的完整可见集合和必要时的本地位置纠正。
    Presence {
        /// 服务端接受的脚底中心，未发生纠正时为空。
        correction: Option<[f32; 3]>,
        /// 仅含其他玩家，按稳定编号升序排列。
        players: Vec<VisiblePlayer>,
        /// 收包时刻，用于拒绝已过期的队列内容。
        received: std::time::Instant,
    },
    /// 在线玩家列表刷新。
    Roster {
        /// 服务端当前发布的场景修订号。
        revision: u64,
        /// 当前活跃玩家列表。
        players: Vec<PlayerInfo>,
    },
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
    },
}
