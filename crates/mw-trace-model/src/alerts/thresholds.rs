//! 全部自动报警规则的集中阈值配置。调整灵敏度只改这一处。

use mw_optrace::chunks::STALL_THRESHOLD_US;

/// 7 条自动报警规则的阈值表。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thresholds {
    // --- 拒绝率高 ---
    /// 计算拒绝率前至少需要已得出结论的操作数。
    pub reject_min_ops: usize,
    /// 拒绝率预警阈值（0..=1）。
    pub reject_warn_ratio: f64,
    /// 拒绝率严重阈值（0..=1）。
    pub reject_high_ratio: f64,

    // --- 拉回频繁 ---
    /// 统计拉回次数的滑动时间窗（微秒）。
    pub rollback_window_us: u64,
    /// 窗口内拉回次数预警阈值。
    pub rollback_warn_count: usize,
    /// 窗口内拉回次数严重阈值。
    pub rollback_high_count: usize,

    // --- 区块超时不出 ---
    /// 区块停留在非终态超过此时长即判定为超时（微秒）。
    pub chunk_timeout_us: u64,
    /// 超时区块数量达到此值时升级为严重。
    pub chunk_timeout_high_count: usize,

    // --- 掉帧 ---
    /// 计算 `p99` 至少需要的帧数。
    pub frame_min_samples: usize,
    /// 有效帧耗时 `p99` 预警阈值（毫秒）。
    pub frame_warn_p99_ms: f64,
    /// 有效帧耗时 `p99` 严重阈值（毫秒）。
    pub frame_high_p99_ms: f64,
    /// 有效帧耗时 `p99` 危急阈值（毫秒）。
    pub frame_critical_p99_ms: f64,

    // --- 命令排队越积越长 ---
    /// 评估排队耗时至少需要的操作数。
    pub queue_min_ops: usize,
    /// 近期排队中位耗时预警阈值（微秒）。
    pub queue_warn_us: u64,
    /// 近期排队中位耗时严重阈值（微秒）。
    pub queue_high_us: u64,
    /// 判定“越积越长”的尾部相对头部增长倍率。
    pub queue_growth_factor: f64,
    /// 队列深度采样的预警值。
    pub queue_depth_warn: u64,
    /// 队列深度采样的严重值。
    pub queue_depth_high: u64,

    // --- 往返时间突增 ---
    /// 评估往返时间至少需要的单次成功样本数。
    pub rtt_min_samples: usize,
    /// 基线中位数的下限（微秒），避免极低延迟局域网的微波动误报。
    pub rtt_baseline_min_us: u64,
    /// 近期往返时间相对基线的突增倍率。
    pub rtt_spike_factor: f64,
    /// 触发突增报警的绝对下限（微秒）。
    pub rtt_min_spike_us: u64,
    /// 达到严重级别的往返时间（微秒）。
    pub rtt_high_us: u64,

    // --- 两端状态不一致 ---
    /// 同一操作两端位置偏差的预警阈值（格）。
    pub pos_mismatch_blocks: f64,
    /// 同一操作两端位置偏差的严重阈值（格）。
    pub pos_mismatch_high_blocks: f64,
    /// 状态比对报告中升级为危急的分歧系统数量。
    pub state_critical_systems: usize,
}

/// 默认阈值，经过正常 10 分钟模拟验证无误报。
pub const DEFAULT_THRESHOLDS: Thresholds = Thresholds {
    reject_min_ops: 10,
    reject_warn_ratio: 0.20,
    reject_high_ratio: 0.40,

    rollback_window_us: 30_000_000,
    rollback_warn_count: 3,
    rollback_high_count: 6,

    chunk_timeout_us: STALL_THRESHOLD_US,
    chunk_timeout_high_count: 4,

    frame_min_samples: 30,
    frame_warn_p99_ms: 33.4,
    frame_high_p99_ms: 50.0,
    frame_critical_p99_ms: 100.0,

    queue_min_ops: 8,
    queue_warn_us: 100_000,
    queue_high_us: 250_000,
    queue_growth_factor: 1.5,
    queue_depth_warn: 16,
    queue_depth_high: 48,

    rtt_min_samples: 10,
    rtt_baseline_min_us: 5_000,
    rtt_spike_factor: 3.0,
    rtt_min_spike_us: 150_000,
    rtt_high_us: 400_000,

    pos_mismatch_blocks: 1.5,
    pos_mismatch_high_blocks: 3.0,
    state_critical_systems: 3,
};

impl Default for Thresholds {
    fn default() -> Self {
        DEFAULT_THRESHOLDS
    }
}
