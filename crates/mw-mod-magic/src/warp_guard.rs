//! 失稳停机、稳谐砖恢复与输出保护封装，接入 `mw-rites::warp`。
//!
//! 本模块不改动既有注谐台站点存档格式；提供独立可存读档的 [`WarpGuard`] 状态机与只读 [`WarpView`]，
//! 供宿主在注谐台开工前与在制批次收尾时核验失稳计数及输出保护。

use crate::tuning::{WARP_STOP_AT, WARP_WARN_AT};
use mw_rites::{BatchRefuse, Table as WarpTable, WarpNotice};

const SAVE_VERSION: u8 = 1;

/// 失稳状态的只读快照，供警告与停机提示使用。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WarpView {
    /// 当前累计失稳计数。
    pub counter: u32,
    /// 是否允许开始新批次。
    pub can_start: bool,
    /// 当前告警等级。
    pub notice: WarpNotice,
    /// 预警阈值（待平衡）。
    pub warn_at: u32,
    /// 停机阈值（待平衡）。
    pub stop_at: u32,
}

/// 失稳停机与输出保护状态机。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WarpGuard {
    inner: WarpTable,
}

impl WarpGuard {
    /// 创建零失稳的新状态机。
    pub fn new() -> Self {
        Self::default()
    }

    /// 当前累计失稳计数。
    pub fn counter(&self) -> u32 {
        self.inner.counter()
    }

    /// 是否允许开新批次（失稳计数低于停机阈值）。
    pub fn can_start(&self) -> bool {
        self.inner.can_start()
    }

    /// 当前失稳告警等级。
    pub fn notice(&self) -> WarpNotice {
        match self.inner.counter() {
            c if c < WARP_WARN_AT => WarpNotice::None,
            c if c < WARP_STOP_AT => WarpNotice::Warn,
            _ => WarpNotice::Stop,
        }
    }

    /// 使用稳谐砖恢复：失稳计数清零并恢复开新批能力。
    pub fn stabilize(&mut self) {
        self.inner.stabilize();
    }

    /// 新批次结算：失稳停机或输出保护拒绝时返回错误且不改计数。
    pub fn on_craft(
        &mut self,
        destroyed_free: u32,
        destroy_allowed: bool,
        tank_room: u32,
    ) -> Result<WarpNotice, BatchRefuse> {
        self.inner
            .on_craft(destroyed_free, destroy_allowed, tank_room)
    }

    /// 已开工批次收尾：即便新批次被停机仍允许收尾，但仍受输出保护约束。
    pub fn finish_started(
        &mut self,
        free: u32,
        destroy_allowed: bool,
        tank_room: u32,
    ) -> Result<WarpNotice, BatchRefuse> {
        self.inner.finish_started(free, destroy_allowed, tank_room)
    }

    /// 导出只读快照视图。
    pub fn view(&self) -> WarpView {
        WarpView {
            counter: self.counter(),
            can_start: self.can_start(),
            notice: self.notice(),
            warn_at: WARP_WARN_AT,
            stop_at: WARP_STOP_AT,
        }
    }

    /// 编码为定长版本化字节。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(5);
        out.push(SAVE_VERSION);
        out.extend(self.inner.counter().to_le_bytes());
        out
    }

    /// 解码并校验版本与尾字节，O(1) 无损恢复失稳计数。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        const BAD: &str = "失稳状态存档无效";
        let [SAVE_VERSION, rest @ ..] = bytes else {
            return Err(BAD.into());
        };
        let Ok(raw) = <[u8; 4]>::try_from(rest) else {
            return Err(BAD.into());
        };
        let lost = u32::from_le_bytes(raw);
        let mut inner = WarpTable::default();
        if lost > 0 {
            inner
                .finish_started(lost, true, 0)
                .map_err(|_| BAD.to_owned())?;
        }
        Ok(Self { inner })
    }
}
