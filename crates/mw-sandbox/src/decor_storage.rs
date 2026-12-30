//! 纯底座建筑互动装饰存储规则：木质置物架、雕纹书架与讲台。
//!
//! 仅包含与渲染、网络解耦的确定性状态机与信号映射规则，保证每批物品只归属一处。

/// 单个木质置物架的展示槽数量。
pub const SHELF_SLOTS: usize = 3;
/// 横向联动互换最多支持的连续置物架格数。
pub const MAX_LINKED_SHELVES: usize = 3;
/// 玩家快捷栏总格数。
pub const HOTBAR_LEN: usize = 9;
/// 雕纹书架的独立存书槽数量。
pub const BOOKCASE_SLOTS: usize = 6;
/// 讲台信号比较器的最大输出强度。
pub const LECTERN_MAX_SIGNAL: u8 = 15;

/// 置物架与快捷栏之间流转的物品堆。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredStack {
    /// 物品键名。
    pub item_key: String,
    /// 堆叠数量。
    pub count: u16,
}

impl StoredStack {
    /// 创建物品堆。
    pub fn new(item_key: impl Into<String>, count: u16) -> Self {
        Self {
            item_key: item_key.into(),
            count,
        }
    }
}

/// 雕纹书架可存放的书籍品类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BookKind {
    /// 普通成书。
    PlainBook,
    /// 卷轴。
    Scroll,
    /// 署名成书。
    SignedBook,
    /// 未署名草稿。
    DraftBook,
}

/// 雕纹书架中的单册记录。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredVolume {
    /// 书籍品类。
    pub kind: BookKind,
    /// 书名或标题。
    pub title: String,
}

impl StoredVolume {
    /// 创建单册书籍记录。
    pub fn new(kind: BookKind, title: impl Into<String>) -> Self {
        Self {
            kind,
            title: title.into(),
        }
    }
}

/// 装饰存储规则错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecorStorageError {
    /// 槽位下标越界：`(请求下标, 槽位上限)`。
    InvalidSlot(usize, usize),
    /// 目标槽位已被占用。
    SlotOccupied(usize),
    /// 横向联动置物架数量非法：`(传入数量, 最大上限)`。
    LinkCountInvalid(usize, usize),
    /// 讲台已有成书。
    LecternOccupied,
    /// 讲台为空，无法翻页。
    LecternEmpty,
    /// 翻页页码或总页数非法：`(请求页码, 总页数)`。
    InvalidPage(u16, u16),
}

/// 木质置物架：3 个独立展示槽，可横向至多 3 格联动互换快捷栏右 3/6/9 格。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DisplayShelf {
    slots: [Option<StoredStack>; SHELF_SLOTS],
}

impl DisplayShelf {
    /// 创建空置物架。
    pub fn new() -> Self {
        Self::default()
    }
    /// 读取指定槽位内容。
    pub fn slot(&self, index: usize) -> Option<&StoredStack> {
        self.slots.get(index).and_then(Option::as_ref)
    }
    /// 返回全部 3 个槽位的只读引用。
    pub fn slots(&self) -> &[Option<StoredStack>; SHELF_SLOTS] {
        &self.slots
    }
    /// 单槽互换手持物品，返回换回的旧物品。
    pub fn swap_slot(
        &mut self,
        index: usize,
        held: Option<StoredStack>,
    ) -> Result<Option<StoredStack>, DecorStorageError> {
        let slot = self
            .slots
            .get_mut(index)
            .ok_or(DecorStorageError::InvalidSlot(index, SHELF_SLOTS))?;
        Ok(std::mem::replace(slot, held))
    }
}

/// 计算横向联动置物架在当前通电状态下会互换快捷栏最右侧的格数（0、3、6 或 9）。
pub fn linked_hotbar_span(linked_count: usize, powered: bool) -> usize {
    if !powered || linked_count == 0 {
        return 0;
    }
    linked_count.min(MAX_LINKED_SHELVES) * SHELF_SLOTS
}

/// 将横向相连的 1–3 个置物架与快捷栏最右侧 3/6/9 格一次性互换。
///
/// 未通电时不发生任何改动并返回 `Ok(0)`；通电时返回实际互换的快捷栏格数。
pub fn swap_linked_shelves(
    shelves: &mut [DisplayShelf],
    hotbar: &mut [Option<StoredStack>; HOTBAR_LEN],
    powered: bool,
) -> Result<usize, DecorStorageError> {
    if shelves.is_empty() || shelves.len() > MAX_LINKED_SHELVES {
        return Err(DecorStorageError::LinkCountInvalid(
            shelves.len(),
            MAX_LINKED_SHELVES,
        ));
    }
    if !powered {
        return Ok(0);
    }
    let span = shelves.len() * SHELF_SLOTS;
    let start = HOTBAR_LEN - span;
    for (shelf_idx, shelf) in shelves.iter_mut().enumerate() {
        for slot_idx in 0..SHELF_SLOTS {
            let hotbar_idx = start + shelf_idx * SHELF_SLOTS + slot_idx;
            std::mem::swap(&mut shelf.slots[slot_idx], &mut hotbar[hotbar_idx]);
        }
    }
    Ok(span)
}

/// 雕纹书架：6 个独立存书槽，比较器输出最后一次实际交互的槽号（1–6，未交互为 0）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CarvedBookcase {
    slots: [Option<StoredVolume>; BOOKCASE_SLOTS],
    last_interacted_slot: Option<usize>,
}

impl CarvedBookcase {
    /// 创建空雕纹书架。
    pub fn new() -> Self {
        Self::default()
    }
    /// 读取指定槽位（0..6）的书籍。
    pub fn slot(&self, index: usize) -> Option<&StoredVolume> {
        self.slots.get(index).and_then(Option::as_ref)
    }
    /// 当前已存放的书籍数量。
    pub fn occupied_count(&self) -> usize {
        self.slots.iter().filter(|slot| slot.is_some()).count()
    }
    /// 向指定空槽位放入书籍，成功后更新最后交互槽号。
    pub fn insert(&mut self, index: usize, volume: StoredVolume) -> Result<(), DecorStorageError> {
        let slot = self
            .slots
            .get_mut(index)
            .ok_or(DecorStorageError::InvalidSlot(index, BOOKCASE_SLOTS))?;
        if slot.is_some() {
            return Err(DecorStorageError::SlotOccupied(index));
        }
        *slot = Some(volume);
        self.last_interacted_slot = Some(index);
        Ok(())
    }
    /// 从指定槽位取出书籍；仅在确实取出书籍时更新最后交互槽号。
    pub fn take(&mut self, index: usize) -> Result<Option<StoredVolume>, DecorStorageError> {
        let slot = self
            .slots
            .get_mut(index)
            .ok_or(DecorStorageError::InvalidSlot(index, BOOKCASE_SLOTS))?;
        let taken = slot.take();
        if taken.is_some() {
            self.last_interacted_slot = Some(index);
        }
        Ok(taken)
    }
    /// 比较器输出：最后一次成功存取的槽号（1–6），从未交互则输出 0。
    pub fn comparator_signal(&self) -> u8 {
        self.last_interacted_slot.map_or(0, |idx| (idx + 1) as u8)
    }
}

/// 讲台：放置成书供多人共读，翻页触发 1 步信号脉冲，比较器按页码映射 1–15。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReadingLectern {
    has_book: bool,
    page_count: u16,
    current_page: u16,
    pulse_ticks: u8,
}

impl ReadingLectern {
    /// 创建空讲台。
    pub fn new() -> Self {
        Self::default()
    }
    /// 讲台上是否放有成书。
    pub fn has_book(&self) -> bool {
        self.has_book
    }
    /// 当前成书总页数；空讲台返回 0。
    pub fn page_count(&self) -> u16 {
        self.page_count
    }
    /// 当前所在页码（从 1 开始）；空讲台返回 0。
    pub fn current_page(&self) -> u16 {
        if self.has_book {
            self.current_page + 1
        } else {
            0
        }
    }
    /// 当前是否处于翻页信号脉冲步内。
    pub fn pulse_active(&self) -> bool {
        self.pulse_ticks > 0
    }
    /// 推进 1 个逻辑步，衰减翻页信号脉冲。
    pub fn advance_step(&mut self) {
        self.pulse_ticks = self.pulse_ticks.saturating_sub(1);
    }
    /// 放置一本具有 `page_count`（≥ 1）页的成书，初始停留在第 1 页。
    pub fn place_book(&mut self, page_count: u16) -> Result<(), DecorStorageError> {
        if self.has_book {
            return Err(DecorStorageError::LecternOccupied);
        }
        if page_count == 0 {
            return Err(DecorStorageError::InvalidPage(1, 0));
        }
        self.has_book = true;
        self.page_count = page_count;
        self.current_page = 0;
        self.pulse_ticks = 0;
        Ok(())
    }
    /// 取走讲台上的成书并复位状态。
    pub fn take_book(&mut self) -> Option<u16> {
        if !self.has_book {
            return None;
        }
        let pages = self.page_count;
        *self = Self::default();
        Some(pages)
    }
    /// 翻到指定页码（1..=总页数）。若页码发生变化则触发 1 步信号脉冲并返回 `Ok(true)`。
    pub fn turn_page(&mut self, target_page: u16) -> Result<bool, DecorStorageError> {
        if !self.has_book {
            return Err(DecorStorageError::LecternEmpty);
        }
        if target_page == 0 || target_page > self.page_count {
            return Err(DecorStorageError::InvalidPage(target_page, self.page_count));
        }
        let next = target_page - 1;
        if next == self.current_page {
            return Ok(false);
        }
        self.current_page = next;
        self.pulse_ticks = 1;
        Ok(true)
    }
    /// 比较器信号输出：空讲台 0；单页成书 15；多页成书线性映射至 1–15。
    pub fn comparator_signal(&self) -> u8 {
        if !self.has_book {
            return 0;
        }
        if self.page_count == 1 {
            return LECTERN_MAX_SIGNAL;
        }
        let num = u32::from(self.current_page) * u32::from(LECTERN_MAX_SIGNAL - 1);
        let den = u32::from(self.page_count - 1);
        1 + (num / den) as u8
    }
}
