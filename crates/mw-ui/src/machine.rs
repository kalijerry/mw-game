//! 机器界面框架：设备实现 `MachineModel` 描述槽位和量表，界面负责布局与交互。

use mw_items::player::HOTBAR;
use mw_items::sort::sort_range;
use mw_items::PlayerInv;

use crate::action::UiAction;
use crate::anim::AlertPulse;
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::inventory_layout::main_rows;
use crate::machine_ctx::Ctx;
use crate::machine_recipe;
use crate::machine_status::BAR_SPACE;
use crate::slots::{Region, SlotEvent, SlotPanel, Target};
use crate::theme::*;
use crate::ui_audio::UiSound;
use crate::widgets::grid_rects;
use crate::Data;

pub use crate::machine_spec::{GaugeKind, GaugeSpec, MachineSpec, SlotRole, SlotSpec};
pub use crate::machine_status::Tone;
mod blocks;
mod deposit;
#[cfg(test)]
mod disabled_tests;
mod draw;
mod faces;
mod gauges;
mod model;
mod place;
mod side;
use deposit::Deposit;
pub use model::{FaceIo, MachineModel, ROW_HEIGHT};
use place::Placement;

pub struct MachineScreen {
    pub panel: SlotPanel,
    rect: Rect,
    origin: (f32, f32),
    size: (f32, f32),
    /// 配方列表开着时是页码。
    picker: Option<usize>,
    /// 配方列表搜索关键词。
    picker_query: String,
    /// 工艺箭流动画相位（仅由 `UiEvent::Tick` 推进）。
    phase: f32,
    /// 阻塞/缺电告警呼吸通道。
    alert: AlertPulse,
    /// 是否开启“减弱动态效果”。
    reduced_motion: bool,
    sounds: Vec<UiSound>,
}

impl MachineScreen {
    /// 窗口外框，查询栏据此避开它。
    pub(crate) fn panel_rect(&self) -> Rect {
        self.rect
    }

    /// 同步无障碍“减弱动态效果”开关。
    pub fn set_reduced_motion(&mut self, reduced: bool) {
        self.reduced_motion = reduced;
    }

    /// 配方选择浮层是否正处于文本过滤输入态。
    pub fn picker_typing(&self) -> bool {
        self.picker.is_some()
    }

    /// `capacity` 是玩家背包的格数；背带加格后主背包不止三行。
    pub fn new(size: (f32, f32), machine: &dyn MachineModel, capacity: usize) -> Self {
        let spec = machine.spec();
        let step = SLOT_SIZE + SLOT_GAP;
        let main_rows = main_rows(capacity);
        let top = if machine.status().is_some() {
            BAR_SPACE
        } else {
            0.0
        };
        let below = if machine.readout().is_some() {
            ROW_HEIGHT
        } else {
            0.0
        };
        let Placement { rect, origin, bag } =
            place::place(size, top, spec.height + below, capacity);
        let mut slots: Vec<(Rect, Target)> = spec
            .slots
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let r = Rect::new(origin.0 + s.x, origin.1 + s.y, SLOT_SIZE, SLOT_SIZE);
                (
                    r,
                    Target {
                        region: Region::Machine,
                        index: i,
                    },
                )
            })
            .collect();
        for (i, r) in grid_rects(bag.0, bag.1, 9, main_rows)
            .into_iter()
            .enumerate()
        {
            if HOTBAR + i < capacity {
                slots.push((
                    r,
                    Target {
                        region: Region::Player,
                        index: HOTBAR + i,
                    },
                ));
            }
        }
        for (i, r) in grid_rects(bag.0, bag.1 + main_rows as f32 * step + 8.0, 9, 1)
            .into_iter()
            .enumerate()
        {
            slots.push((
                r,
                Target {
                    region: Region::Player,
                    index: i,
                },
            ));
        }
        Self {
            panel: SlotPanel::new(slots),
            rect,
            origin,
            size,
            picker: None,
            picker_query: String::new(),
            phase: 0.0,
            alert: AlertPulse::default(),
            reduced_motion: false,
            sounds: Vec::new(),
        }
    }

    /// 取出并清空本页待播放的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    /// 标题栏右侧的“整理”按钮。
    fn sort_button(&self) -> Rect {
        Rect::new(
            self.rect.right() - PAD - 52.0,
            self.rect.y + 4.0,
            52.0,
            20.0,
        )
    }

    /// 标题栏右侧的“补盖厂房”按钮（非整理容器才会出现）。
    fn hall_button(&self) -> Rect {
        Rect::new(
            self.rect.right() - PAD - 80.0,
            self.rect.y + 4.0,
            80.0,
            20.0,
        )
    }

    pub fn event(
        &mut self,
        ev: &UiEvent,
        data: &Data,
        player: &mut PlayerInv,
        machine: &mut dyn MachineModel,
    ) -> Vec<UiAction> {
        if let UiEvent::Tick { dt } = *ev {
            let dt = crate::input::clamp_dt(dt);
            self.alert.set_active(machine.tone() == Tone::Blocked);
            self.alert.step(dt, self.reduced_motion);
            if !self.reduced_motion && machine.tone() == Tone::Running {
                self.phase = (self.phase + dt * 1.4).rem_euclid(1.0);
            }
            let mut ctx = Ctx { player, machine };
            let dropped = self.panel.step(data.items, &mut ctx);
            self.sounds.extend(self.panel.take_sounds());
            return dropped.into_iter().map(UiAction::Drop).collect();
        }
        if self.picker.is_some() {
            if let Some(sound) = self.picker_event(ev, machine) {
                self.sounds.push(sound);
            }
            return Vec::new();
        }
        if matches!(ev, UiEvent::Key(Key::Inventory | Key::Escape)) {
            let held = player.cursor.0.take();
            let carried = held.is_some();
            let rest = held.and_then(|s| player.give(data.items, s));
            // 联机时手上那叠要让服务端也收回。
            if carried && rest.is_none() {
                self.panel.record_cursor_return();
            }
            // 地面还不能保存附加数据，满包时维持界面和光标上的余量。
            if let Some(stack) = rest.filter(|s| s.data.is_some()) {
                player.cursor.0 = Some(stack);
                self.sounds.push(UiSound::Denied);
                return Vec::new();
            }
            let mut actions: Vec<_> = rest.into_iter().map(UiAction::Drop).collect();
            actions.push(UiAction::Closed);
            self.sounds.push(UiSound::Back);
            return actions;
        }
        if let UiEvent::Press {
            button: b @ (Button::Left | Button::Right),
            ..
        } = ev
        {
            if machine_recipe::click(
                machine,
                self.origin,
                self.panel.pointer,
                *b == Button::Right,
                &mut self.picker,
                &mut self.picker_query,
            ) {
                self.sounds.push(UiSound::Click);
                return Vec::new();
            }
        }
        if let UiEvent::Press {
            button: Button::Left,
            ..
        } = ev
        {
            if self.side_click(machine) {
                self.sounds.push(UiSound::Click);
                return Vec::new();
            }
            let (x, y) = self.panel.pointer;
            if machine.sortable() {
                for which in [Deposit::All, Deposit::Matching] {
                    if self.deposit_button(which).contains(x, y) {
                        self.sounds.push(UiSound::Click);
                        return self.deposit(which, data, player, machine);
                    }
                }
            }
            if machine.sortable() && self.sort_button().contains(x, y) {
                let n = machine.inv().len();
                sort_range(data.items, machine.inv_mut(), 0..n, &[]);
                self.panel.record_sort();
                self.sounds.push(UiSound::Click);
                return Vec::new();
            }
            if !machine.sortable() && machine.can_cover_hall() && self.hall_button().contains(x, y)
            {
                self.sounds.push(UiSound::Click);
                return vec![UiAction::CoverHall];
            }
        }
        if matches!(
            ev,
            UiEvent::Press {
                button: Button::Right,
                shift: false,
            }
        ) && self.toggle_slot_click(player, machine)
        {
            return Vec::new();
        }
        let mut ctx = Ctx { player, machine };
        let events = self.panel.event(ev, data.items, &mut ctx);
        self.sounds.extend(self.panel.take_sounds());
        let mut actions = Vec::new();
        for e in events {
            match e {
                SlotEvent::Dropped(s) => actions.push(UiAction::Drop(s)),
                SlotEvent::Sort => {
                    ctx.player.sort_main(data.items);
                }
                SlotEvent::ToggleLock(i) => {
                    ctx.player.toggle_lock(i);
                    let locked = ctx.player.locked.contains(&i);
                    self.sounds.push(UiSound::Toggle(locked));
                }
                SlotEvent::Changed => {}
            }
        }
        actions
    }
}
