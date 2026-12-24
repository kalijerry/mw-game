//! 旁路软锁检测器：持续移动无位移、重复界面操作无响应、加载超时、死亡循环与邮箱停滞。

use mw_playtest::{AnomalyKind, OracleEvent, Severity};
use mw_world::Coord;
use serde_json::{json, Value};
use std::collections::VecDeque;
mod observe_ui_action;

/// 软锁检测阈值配置。
#[derive(Clone, Debug)]
pub struct SoftlockConfig {
    /// 持续移动判定的最小停滞模拟拍数。
    pub move_stall_ticks: u64,
    /// 移动位移判定阈值（米/格）。
    pub move_eps: f64,
    /// 相同界面操作无状态变化的连续次数阈值。
    pub repeat_ui_limit: u32,
    /// 加载页超时毫秒数。
    pub loading_timeout_ms: u64,
    /// 死亡循环统计窗口（毫秒）。
    pub death_window_ms: u64,
    /// 窗口内触发死亡循环的最少死亡次数。
    pub death_loop_count: usize,
    /// 邮箱待处理命令停滞阈值（毫秒）。
    pub mailbox_stall_ms: u64,
}

impl Default for SoftlockConfig {
    fn default() -> Self {
        Self {
            move_stall_ticks: 120,
            move_eps: 0.05,
            repeat_ui_limit: 5,
            loading_timeout_ms: 30_000,
            death_window_ms: 20_000,
            death_loop_count: 3,
            mailbox_stall_ms: 10_000,
        }
    }
}

/// 单拍软锁观测快照（纯只读输入，不含任何控制指令）。
#[derive(Clone, Debug, Default)]
pub struct SoftlockSample {
    /// 当前模拟拍号。
    pub sim_tick: u64,
    /// 当前渲染帧序号。
    pub frame_index: u64,
    /// 会话已运行毫秒数。
    pub elapsed_ms: u64,
    /// 玩家是否正在持续输入移动。
    pub moving: bool,
    /// 玩家当前连续坐标（用于位移判定）。
    pub position: [f64; 3],
    /// 可选关联世界整数坐标（64 位 `Coord`）。
    pub location: Option<[Coord; 3]>,
    /// 是否处于加载界面。
    pub loading: bool,
    /// 当前邮箱积压命令数。
    pub mailbox_pending: usize,
    /// 当前邮箱已完成处理序号（无进展时保持不变）。
    pub mailbox_drained_seq: u64,
}

#[derive(Default)]
struct StallLatch {
    since_ms: Option<u64>,
    alerted: bool,
}

impl StallLatch {
    fn poll(&mut self, active: bool, elapsed_ms: u64, limit_ms: u64) -> Option<u64> {
        if !active {
            *self = Self::default();
            return None;
        }
        let waited = elapsed_ms.saturating_sub(*self.since_ms.get_or_insert(elapsed_ms));
        if !self.alerted && waited >= limit_ms {
            self.alerted = true;
            Some(waited)
        } else {
            None
        }
    }
}

/// 软锁状态机检测器（边沿触发，避免同一软锁重复刷屏）。
pub struct SoftlockDetector {
    cfg: SoftlockConfig,
    move_anchor: Option<([f64; 3], u64)>,
    move_alerted: bool,
    last_ui: Option<(String, u64)>,
    ui_repeat: u32,
    ui_alerted: bool,
    loading: StallLatch,
    mailbox: StallLatch,
    last_mailbox_seq: u64,
    deaths_ms: VecDeque<u64>,
    death_alerted: bool,
}

impl Default for SoftlockDetector {
    fn default() -> Self {
        Self::new(SoftlockConfig::default())
    }
}

fn event(
    seq: u64,
    sim_tick: u64,
    frame_index: u64,
    severity: Severity,
    summary: String,
    detail: Value,
    location: Option<[Coord; 3]>,
) -> OracleEvent {
    OracleEvent {
        seq,
        sim_tick,
        frame_index,
        kind: AnomalyKind::SoftLock,
        severity,
        summary,
        detail: Some(detail),
        location,
    }
}

impl SoftlockDetector {
    /// 使用给定阈值配置创建软锁检测器。
    pub fn new(cfg: SoftlockConfig) -> Self {
        Self {
            cfg,
            move_anchor: None,
            move_alerted: false,
            last_ui: None,
            ui_repeat: 0,
            ui_alerted: false,
            loading: StallLatch::default(),
            mailbox: StallLatch::default(),
            last_mailbox_seq: 0,
            deaths_ms: VecDeque::new(),
            death_alerted: false,
        }
    }

    /// 推进一次通用快照观测（移动、加载、邮箱停滞），返回新触发的异常事件。
    pub fn observe(
        &mut self,
        s: &SoftlockSample,
        next_seq: &mut impl FnMut() -> u64,
    ) -> Vec<OracleEvent> {
        let mut out = Vec::new();
        out.extend(self.check_movement(s, next_seq));
        if let Some(waited) =
            self.loading
                .poll(s.loading, s.elapsed_ms, self.cfg.loading_timeout_ms)
        {
            out.push(event(
                next_seq(),
                s.sim_tick,
                s.frame_index,
                Severity::Blocker,
                format!("加载页已持续 {waited} 毫秒未退出"),
                json!({"subtype": "loading_timeout", "waited_ms": waited}),
                s.location,
            ));
        }
        let progressed = s.mailbox_drained_seq != self.last_mailbox_seq;
        if progressed {
            self.last_mailbox_seq = s.mailbox_drained_seq;
            self.mailbox = StallLatch::default();
        }
        if let Some(waited) = self.mailbox.poll(
            s.mailbox_pending > 0,
            s.elapsed_ms,
            self.cfg.mailbox_stall_ms,
        ) {
            out.push(event(
                next_seq(), s.sim_tick, s.frame_index, Severity::Blocker,
                format!("邮箱有 {} 条待处理命令且停滞 {waited} 毫秒无响应", s.mailbox_pending),
                json!({"subtype": "mailbox_stall", "pending": s.mailbox_pending, "waited_ms": waited}), s.location,
            ));
        }
        out
    }
}
