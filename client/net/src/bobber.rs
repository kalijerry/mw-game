//! 由后台联机工作线程发回主线程的钓鱼浮漂快照。
use mw_world::Coord;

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
