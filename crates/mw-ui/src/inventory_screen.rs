//! 背包界面：主背包、快捷栏、整合装备侧翼与合成格（2×2 随身 / 3×3 工作台）。

use std::cell::Cell;

use mw_items::player::PLAYER_SLOTS;
use mw_items::{ItemRegistry, PlayerInv};

use crate::action::UiAction;
use crate::diet_panel::DietView;
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::inventory_layout::{layout_with_diet, Bag};
use crate::slots::{Region, SlotEvent, SlotPanel, Target};
use crate::ui_audio::UiSound;
use crate::Data;
use ctx::Ctx;

pub struct InventoryScreen {
    pub panel: SlotPanel,
    /// 手柄/键盘当前聚焦的格子下标（对应 `panel.slots`）。
    pub focus: Option<usize>,
    /// 上一次排版的外框。画的时候也更新：打开后还没有任何输入时，查询栏要靠它让位。
    rect: Cell<Rect>,
    size: (f32, f32),
    pub(crate) dim: usize,
    key: (usize, usize, bool, bool, Bag),
    /// 正在改设置的那件背包升级。
    config: Option<usize>,
    title: &'static str,
    /// 是否显示饮食营养标签（生存随身背包为真，创造与工作台为假）。
    show_diet: bool,
    /// 饮食营养面板当前是否展开。
    diet_open: bool,
    /// 当前帧注入的饮食营养只读视图快照。
    diet: Option<DietView>,
    sounds: Vec<UiSound>,
    pub(crate) ghost: Option<ghost::GhostRecipe>,
}

impl InventoryScreen {
    /// 窗口外框，查询栏据此避开它。
    pub(crate) fn panel_rect(&self) -> Rect {
        self.rect.get()
    }

    /// `dim` 为合成格边长，2 或 3。`size` 为界面逻辑尺寸。
    pub fn new(size: (f32, f32), dim: usize) -> Self {
        let dim = dim.clamp(2, 3);
        let show_diet = dim == 2;
        let l = layout_with_diet(size, dim, PLAYER_SLOTS, 0, show_diet, false, Bag::default());
        Self {
            panel: SlotPanel::new(l.slots),
            focus: None,
            rect: Cell::new(l.rect),
            size,
            dim,
            key: (PLAYER_SLOTS, 0, show_diet, false, Bag::default()),
            config: None,
            title: if dim == 2 {
                "ui.inv.personal"
            } else {
                "ui.inv.workbench"
            },
            show_diet,
            diet_open: false,
            diet: None,
            sounds: Vec::new(),
            ghost: None,
        }
    }

    /// 注入当前帧饮食营养平衡视图快照。
    pub fn set_diet(&mut self, diet: Option<DietView>) {
        self.diet = diet;
    }

    /// 控制是否显示侧翼「饮食营养」折叠切换标签（创造模式背包页应设为 `false`）。
    pub fn set_show_diet(&mut self, show: bool) {
        self.show_diet = show && self.dim == 2;
        if !self.show_diet {
            self.diet_open = false;
        }
    }

    /// 饮食营养平衡面板当前是否处于展开状态。
    pub fn diet_open(&self) -> bool {
        self.diet_open && self.show_diet
    }

    /// 返回当前「饮食营养」切换按钮矩形（供测试与点击定位）。
    pub fn diet_toggle_rect(&self, reg: &ItemRegistry, player: &PlayerInv) -> Option<Rect> {
        self.current_layout(reg, player).diet_toggle
    }

    /// 背带、收纳包或饮食面板展开态变化后重排格子，保留指针和拖动状态。
    fn relayout(&mut self, reg: &ItemRegistry, player: &PlayerInv) {
        let key = (
            player.capacity(reg),
            player.pack_slots(reg),
            self.show_diet,
            self.diet_open,
            Bag::of(reg, player, self.config),
        );
        if key != self.key {
            let l = layout_with_diet(self.size, self.dim, key.0, key.1, key.2, key.3, key.4);
            self.panel.slots = l.slots;
            self.rect.set(l.rect);
            self.key = key;
        }
    }

    pub(crate) fn current_layout(
        &self,
        reg: &ItemRegistry,
        player: &PlayerInv,
    ) -> crate::inventory_layout::Layout {
        layout_with_diet(
            self.size,
            self.dim,
            player.capacity(reg),
            player.pack_slots(reg),
            self.show_diet,
            self.diet_open,
            Bag::of(reg, player, self.config),
        )
    }

    pub fn event(&mut self, ev: &UiEvent, data: &Data, player: &mut PlayerInv) -> Vec<UiAction> {
        if matches!(ev, UiEvent::Key(Key::Inventory | Key::Escape)) {
            let mut actions = self.close(data.items, player);
            self.sounds.push(UiSound::Back);
            actions.push(UiAction::Closed);
            return actions;
        }
        self.relayout(data.items, player);
        if let UiEvent::Move { x, y } = *ev {
            self.panel.pointer = (x, y);
            self.focus = None;
        }
        if let UiEvent::Press { button, .. } = *ev {
            if self.show_diet {
                let layout = self.current_layout(data.items, player);
                let (x, y) = self.panel.pointer;
                if layout.diet_toggle.is_some_and(|r| r.contains(x, y)) {
                    if button == Button::Left {
                        self.diet_open = !self.diet_open;
                        self.relayout(data.items, player);
                        self.sounds.push(UiSound::Toggle(self.diet_open));
                    }
                    return vec![];
                }
                // 营养读数是界面内容，点击这里不触发格子之外的丢弃和整理。
                if layout.diet_box.is_some_and(|r| r.contains(x, y)) {
                    return vec![];
                }
            }
        }
        if self.open_settings(ev, data.items, player) {
            return vec![];
        }
        if let Some(actions) = self.nav_event(ev, data, player) {
            return actions;
        }
        let mut ctx = Ctx {
            reg: data.items,
            spill: Vec::new(),
            player,
            dim: self.dim,
            recipes: data.recipes,
        };
        let mut actions = Vec::new();
        let first = self.panel.ops.len();
        let events = self.panel.event(ev, data.items, &mut ctx);
        self.sounds.extend(self.panel.take_sounds());
        let dim = u16::try_from(self.dim).unwrap_or(2);
        for op in self.panel.ops.iter_mut().skip(first) {
            if op.kind == crate::slot_ops::KIND_CRAFT {
                op.slot2 = dim;
            }
        }
        for e in events {
            match e {
                SlotEvent::Dropped(s) => actions.push(UiAction::Drop(s)),
                SlotEvent::Sort
                    if matches!(
                        ev,
                        UiEvent::Press {
                            button: Button::Middle,
                            ..
                        }
                    ) =>
                {
                    ctx.player.sort_main(data.items)
                }
                SlotEvent::ToggleLock(i) => {
                    ctx.player.toggle_lock(i);
                    self.sounds
                        .push(UiSound::Toggle(ctx.player.locked.contains(&i)));
                }
                _ => {}
            }
        }
        actions.extend(ctx.spill.into_iter().map(UiAction::Drop));
        self.sync_ghost(player);
        actions
    }

    /// 空手右键装着的升级：打开或收起它的设置，只改界面，不记操作。
    fn open_settings(&mut self, ev: &UiEvent, reg: &ItemRegistry, player: &PlayerInv) -> bool {
        let right = matches!(
            ev,
            UiEvent::Press {
                button: Button::Right,
                ..
            }
        );
        let at = self.panel.hit().filter(|t| t.region == Region::PackUpgrade);
        let Some(t) = at.filter(|_| right && player.cursor.0.is_none()) else {
            return false;
        };
        if t.index >= player.pack_upgrades(reg).len() {
            return false;
        }
        self.config = (self.config != Some(t.index)).then_some(t.index);
        self.sounds.push(UiSound::Toggle(self.config.is_some()));
        self.relayout(reg, player);
        true
    }

    /// 关闭时把合成格和指针上的物品还给背包，放不下的丢出。
    pub fn close(&mut self, reg: &ItemRegistry, player: &mut PlayerInv) -> Vec<UiAction> {
        self.ghost = None;
        let mut left = Vec::new();
        if player.grid.slots().iter().any(Option::is_some) || player.cursor.0.is_some() {
            let at = Target {
                region: Region::Grid,
                index: 0,
            };
            crate::slot_ops::record(
                &mut self.panel.ops,
                at,
                crate::slot_ops::KIND_GRID_CLEAR,
                0,
                0,
            );
        }
        for i in 0..player.grid.len() {
            left.extend(player.grid.take_from(i, u32::MAX));
        }
        left.extend(player.cursor.0.take());
        left.into_iter()
            .filter_map(|s| player.give(reg, s))
            .map(UiAction::Drop)
            .collect()
    }
}

mod bag;
mod ctx;
mod draw;
mod figure;
pub mod fill;
mod fill_card;
pub mod ghost;
mod nav;
