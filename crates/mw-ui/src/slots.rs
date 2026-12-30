//! 格子交互：点击、拖动分配、Shift 快速移动。背包、合成台、机器界面共用。

use mw_items::transfer::collect_to_cursor;
use mw_items::{Cursor, Inventory, ItemId, ItemRegistry, ItemStack};

use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::slot_click::{click, finish_drag, held_count};
pub use crate::slot_ops::SlotOp;
use crate::slot_ops::{
    record, record_n, KIND_CLICK, KIND_CRAFT, KIND_GRID_CLEAR, KIND_LOCK, KIND_QUICK, KIND_SORT,
    KIND_THROW,
};
use crate::ui_audio::UiSound;
mod keys;
pub use keys::KeyMode;
pub(crate) use move_all_same::clone_full;
#[cfg(test)]
mod keys_tests;
mod move_all_same;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    Player,
    Grid,
    Machine,
    /// 背带与增容核的升级槽。
    Upgrade,
    /// 背部槽，放收纳包。
    Back,
    /// 收纳包里的格子。
    Pack,
    /// 副手格。
    Off,
    /// 饰品槽，一格一件。
    Trinket,
    /// 护甲槽，一格一件（头盔、胸甲、护腿、靴子）。
    Armor,
    /// 背包上的升级格。
    PackUpgrade,
    /// 升级的设置格：号为 `第几件升级 * FILTER_STRIDE + 格`，格 0 至 8 是名单，
    /// [`FILTER_MODE`] 与 [`FILTER_SWITCH`] 是两个按钮。
    PackFilter,
    /// 合成成品格，只能取。
    Result,
}

/// [`Region::PackFilter`] 格号里每件升级占的跨度。
pub const FILTER_STRIDE: usize = 16;
/// 切换名单含义的按钮格。
pub const FILTER_MODE: usize = 9;
/// 切换启用的按钮格。
pub const FILTER_SWITCH: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub region: Region,
    pub index: usize,
}

/// 界面背后的容器。具体界面实现它，把格子映射到真实的物品容器。
pub trait Containers {
    fn parts(&mut self, region: Region) -> Option<(&mut Inventory, &mut Cursor)>;
    fn cursor(&mut self) -> &mut Cursor;
    /// 玩家能否把该物品放进这一格。输出格返回 false。
    fn allows(&self, t: Target, _item: ItemId) -> bool {
        t.region != Region::Result
    }
    /// 自带放取规则的格子在这里处理点击并返回 `true`，其余走通用的堆叠逻辑。
    fn click_slot(&mut self, _reg: &ItemRegistry, _t: Target) -> bool {
        false
    }
    /// 这一区的格子能不能指着按数字键、副手键、丢弃键。
    fn hand_keys(&self, _region: Region) -> KeyMode {
        KeyMode::Now
    }
    /// Shift 加左键的去向。
    fn quick_move(&mut self, reg: &ItemRegistry, t: Target);
    /// 点击成品格。`all` 为真时尽量连续制作。
    fn take_result(&mut self, reg: &ItemRegistry, all: bool);
    /// 内容变化后的钩子，例如重算合成结果。
    fn changed(&mut self) {}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotEvent {
    Changed,
    /// 在面板外点击，丢出光标上的物品。
    Dropped(ItemStack),
    /// 中键点击，请求整理主背包。
    Sort,
    /// 中键点击背包格，切换该格的锁定（整理时不动）。
    ToggleLock(usize),
}

#[derive(Clone, Debug)]
pub(crate) struct Drag {
    pub(crate) button: Button,
    pub(crate) cells: Vec<Target>,
}

#[derive(Clone, Debug, Default)]
pub struct SlotPanel {
    pub slots: Vec<(Rect, Target)>,
    pub pointer: (f32, f32),
    drag: Option<Drag>,
    /// 自上次取走以来对主背包做过的操作，按发生顺序。
    pub ops: Vec<SlotOp>,
    sounds: Vec<UiSound>,
    paced: keys::Paced,
    /// 创造模式：中键点格子复制一整组到光标上，不再是上锁。
    pub(crate) clone_on_middle: bool,
}

impl SlotPanel {
    /// 记一次整理：窗口上的整理按钮改的是箱格，联机要让服务端也排一遍。
    pub(crate) fn record_sort(&mut self) {
        let at = Target {
            region: Region::Machine,
            index: 0,
        };
        record(&mut self.ops, at, KIND_SORT, 0, 0);
    }

    /// 记一次关窗收回：手上那叠放回背包。
    pub(crate) fn record_cursor_return(&mut self) {
        let at = Target {
            region: Region::Player,
            index: 0,
        };
        record(&mut self.ops, at, KIND_GRID_CLEAR, 0, 0);
    }

    pub fn new(slots: Vec<(Rect, Target)>) -> Self {
        Self {
            slots,
            ..Self::default()
        }
    }

    /// 取出并清空待播放的格子交互音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    pub fn hit(&self) -> Option<Target> {
        self.slots
            .iter()
            .find(|(r, _)| r.contains(self.pointer.0, self.pointer.1))
            .map(|&(_, t)| t)
    }

    /// 正在拖动分配的格子，供界面高亮。
    pub fn dragging(&self) -> &[Target] {
        self.drag.as_ref().map_or(&[], |d| &d.cells)
    }

    pub fn event(
        &mut self,
        ev: &UiEvent,
        reg: &ItemRegistry,
        ctx: &mut dyn Containers,
    ) -> Vec<SlotEvent> {
        let mut out = Vec::new();
        match *ev {
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                let hit = self.hit().filter(|t| t.region != Region::Result);
                if let (Some(d), Some(t)) = (&mut self.drag, hit) {
                    if !d.cells.contains(&t) {
                        d.cells.push(t);
                    }
                }
            }
            UiEvent::Press { button, shift } => self.press(button, shift, reg, ctx, &mut out),
            UiEvent::Release { button } => {
                if let Some(d) = self.drag.take().filter(|d| d.button == button) {
                    finish_drag(reg, ctx, &d, &mut self.ops);
                    out.push(SlotEvent::Changed);
                }
            }
            UiEvent::DoubleClick { shift: true } => {
                self.drag = None;
                if let Some(t) = self.hit().filter(|t| t.region != Region::Result) {
                    Self::move_all_same(&self.slots, reg, ctx, t, &mut self.ops);
                    self.sounds.push(UiSound::Click);
                    out.push(SlotEvent::Changed);
                }
            }
            UiEvent::DoubleClick { shift: false } => {
                self.drag = None;
                // 凑堆只有主背包和容器两处服务端认。
                if let Some(t) = self
                    .hit()
                    .filter(|t| matches!(t.region, Region::Player | Region::Machine))
                {
                    if let Some((inv, cur)) = ctx.parts(t.region) {
                        let before: Vec<u32> = (0..inv.len())
                            .map(|i| inv.get(i).map_or(0, |s| s.count))
                            .collect();
                        collect_to_cursor(reg, inv, cur);
                        // 箱子一侧按格记：服务端逐格把东西收到光标上。
                        if t.region == Region::Machine {
                            for (index, was) in before.into_iter().enumerate() {
                                if inv.get(index).map_or(0, |s| s.count) < was {
                                    let at = Target { index, ..t };
                                    record(&mut self.ops, at, KIND_CLICK, 0, 2);
                                }
                            }
                        } else {
                            record(&mut self.ops, t, KIND_CLICK, 0, 2);
                        }
                        ctx.changed();
                        self.sounds.push(UiSound::Click);
                        out.push(SlotEvent::Changed);
                    }
                }
            }
            UiEvent::Key(key @ (Key::Number(1..=9) | Key::SwapHands)) => {
                let other = match key {
                    Key::Number(n) => Target {
                        region: Region::Player,
                        index: usize::from(n) - 1,
                    },
                    _ => Target {
                        region: Region::Off,
                        index: 0,
                    },
                };
                if self.swap_with(reg, ctx, other) {
                    out.push(SlotEvent::Changed);
                }
            }
            UiEvent::Key(key @ (Key::Drop | Key::DropStack)) => {
                if let Some(s) = self.drop_from(reg, ctx, key == Key::DropStack) {
                    out.push(SlotEvent::Dropped(s));
                }
            }
            UiEvent::Scroll(delta) | UiEvent::ScrollMod { delta, .. } => {
                if let Some(t) = self.hit() {
                    if crate::slot_click::scroll_bundle(reg, ctx, t, delta) {
                        self.sounds.push(UiSound::Tick);
                        out.push(SlotEvent::Changed);
                    }
                }
            }
            _ => {}
        }
        out
    }
}
