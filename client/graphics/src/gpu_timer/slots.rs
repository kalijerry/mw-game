//! 显卡计时的多槽轮转状态机（无 GPU 依赖，便于单元测试）。
//!
//! Metal 4 上同一命令缓冲内对 `MTLCounterSampleBuffer` 调用 `resolveCounters` 会读到 0 或旧值，
//! 因此需要把采样写入与解析拆到不同命令缓冲，并等采样提交完成后再解析。
//! 四个槽位足以同时容纳“录制中 / 等待 GPU 完成 / 待回读解析 / 异步映射”各一帧。

pub(super) const SLOTS: usize = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum SlotState {
    #[default]
    Idle,
    /// Metal 延后解析：时间戳已提交，等待 `on_submitted_work_done` 通知完成。
    WaitGpu,
    /// `resolve_query_set` 与拷贝已录进命令缓冲，等待提交后发起 `map_async`。
    Resolving,
    /// 已发起 `map_async`，等待回读完成回调。
    Mapping,
}

#[derive(Default)]
pub(super) struct SlotRing {
    state: [SlotState; SLOTS],
    next: usize,
}

impl SlotRing {
    /// 从轮转指针起找一个空闲槽位并推进指针；全部占用时返回 `None`。
    pub(super) fn acquire(&mut self) -> Option<usize> {
        let slot = (0..SLOTS)
            .map(|i| (self.next + i) % SLOTS)
            .find(|&s| self.state[s] == SlotState::Idle)?;
        self.next = (slot + 1) % SLOTS;
        Some(slot)
    }

    pub(super) fn state(&self, slot: usize) -> SlotState {
        self.state[slot]
    }

    pub(super) fn set(&mut self, slot: usize, state: SlotState) {
        self.state[slot] = state;
    }

    /// 从最旧槽位起的遍历顺序，确保最后写入 `last` 的是最新的已完成帧。
    pub(super) fn oldest_order(&self) -> [usize; SLOTS] {
        std::array::from_fn(|i| (self.next + i) % SLOTS)
    }
}
