//! 机器窗口的精密工控绘制，以及盖在它上面的可搜索配方浮层事件。

use super::deposit::Deposit;
use mw_items::PlayerInv;

use super::{MachineModel, MachineScreen, ROW_HEIGHT};
use crate::console_frame::{draw_console_button, draw_console_panel, draw_console_scrim};
use crate::draw::{Align, DrawList, FontStyle, IconKind, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::machine_recipe;
use crate::machine_status::{self, BAR_SPACE};
use crate::slot_view::{draw_locks, draw_pointer, draw_slots};
use crate::slots::{Region, Target};
use crate::theme::PAD;
use crate::tokens::{FONT_CAPTION, FONT_MICRO};
use crate::ui_audio::UiSound;
use crate::widgets::{draw_focus_ring, grid_width, tooltip, ButtonVariant};
use crate::Data;

impl MachineScreen {
    /// 配方列表开着时支持搜索过滤、清空按钮、选行、翻页和关闭。
    pub(super) fn picker_event(
        &mut self,
        ev: &UiEvent,
        machine: &mut dyn MachineModel,
    ) -> Option<UiSound> {
        let (Some(page), Some(pick)) = (self.picker, machine.recipes()) else {
            self.picker = None;
            return None;
        };
        match *ev {
            UiEvent::Move { x, y } => self.panel.pointer = (x, y),
            UiEvent::Scroll(d) => {
                self.picker = Some(machine_recipe::scroll(
                    &pick,
                    self.rect,
                    &self.picker_query,
                    page,
                    d,
                ));
            }
            UiEvent::Char(c) if !c.is_control() => {
                self.picker_query.push(c);
                self.picker = Some(0);
            }
            UiEvent::Key(Key::Backspace) => {
                if self.picker_query.pop().is_some() {
                    self.picker = Some(0);
                }
            }
            UiEvent::Key(Key::Inventory | Key::Escape) => {
                self.picker = None;
                self.picker_query.clear();
                return Some(UiSound::Back);
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                let at = self.panel.pointer;
                if let Some(clear) = machine_recipe::clear_rect(self.rect, &self.picker_query) {
                    if clear.contains(at.0, at.1) {
                        self.picker_query.clear();
                        self.picker = Some(0);
                        return Some(UiSound::Click);
                    }
                }
                if machine_recipe::search_rect(self.rect).contains(at.0, at.1) {
                    return None;
                }
                if let Some(choice) =
                    machine_recipe::row_at(&pick, self.rect, &self.picker_query, page, at)
                {
                    machine.choose_recipe(choice);
                    self.picker = None;
                    self.picker_query.clear();
                    return Some(UiSound::Click);
                }
            }
            UiEvent::Press {
                button: Button::Right,
                ..
            } => {
                self.picker = None;
                self.picker_query.clear();
                return Some(UiSound::Back);
            }
            _ => {}
        }
        None
    }

    pub fn draw(
        &self,
        data: &Data,
        player: &PlayerInv,
        machine: &dyn MachineModel,
        out: &mut DrawList,
    ) {
        let reg = data.items;
        let tokens = out.look.tokens();
        draw_console_scrim(out, self.size);
        let accent = if machine.is_storage() {
            tokens.func_power.fg
        } else if machine.sortable() {
            tokens.func_logistics.fg
        } else {
            tokens.func_process.fg
        };
        draw_console_panel(out, self.rect, &machine.spec().title, Some(accent));
        self.draw_blocks(machine, out);
        self.draw_readout_rows(machine, out);
        let readout = machine.readout();
        let machine_bottom = self.origin.1
            + machine.spec().height
            + if readout.is_some() { ROW_HEIGHT } else { 0.0 };
        let face_hint = self.draw_face_groups(machine, machine_bottom, out);
        let stack_at = |t: Target| match t.region {
            Region::Player => player.inv.get(t.index),
            Region::Machine => machine.inv().get(t.index),
            _ => None,
        };
        draw_slots(out, reg, &self.panel, &stack_at, &|t| {
            t.region == Region::Player && t.index == player.selected
        });
        draw_locks(out, &self.panel, &player.locked);
        self.draw_slot_ghosts(reg, machine, out);
        self.draw_disabled_slots(machine, out);
        for &(rect, t) in &self.panel.slots {
            if t.region == Region::Player && player.locked.contains(&t.index) {
                out.frame(rect.inset(1.0), tokens.func_power.fg, 1.0);
            }
        }
        if let Some(target) = self.panel.hit() {
            if let Some(&(rect, _)) = self.panel.slots.iter().find(|&&(_, t)| t == target) {
                draw_focus_ring(out, rect);
            }
        }
        let (px, py) = self.panel.pointer;
        if let Some(text) = readout {
            let y = self.origin.1 + machine.spec().height;
            out.styled_text(
                self.origin.0,
                y + 1.0,
                text,
                FONT_CAPTION,
                FontStyle::MonoNumeric,
                Some(grid_width(9)),
                tokens.text_secondary,
                Align::Left,
            );
        }
        let hint = self.draw_gauges(machine, out);
        if machine.sortable() {
            let r = self.sort_button();
            draw_console_button(
                out,
                r,
                &crate::i18n::tr("ui.machine.sort"),
                ButtonVariant::Secondary,
                Some(IconKind::Refresh),
                r.contains(px, py),
                true,
            );
            for (which, key, icon) in [
                (Deposit::All, "ui.machine.deposit_all", IconKind::ArrowUp),
                (
                    Deposit::Matching,
                    "ui.machine.deposit_same",
                    IconKind::Logistics,
                ),
            ] {
                let r = self.deposit_button(which);
                draw_console_button(
                    out,
                    r,
                    &crate::i18n::tr(key),
                    ButtonVariant::Secondary,
                    Some(icon),
                    r.contains(px, py),
                    true,
                );
            }
        } else if machine.can_cover_hall() {
            let r = self.hall_button();
            draw_console_button(
                out,
                r,
                &crate::i18n::tr("ui.machine.cover_hall"),
                ButtonVariant::Secondary,
                Some(IconKind::Process),
                r.contains(px, py),
                true,
            );
        }
        if let Some(text) = machine.status() {
            let bar = Rect::new(
                self.origin.0,
                self.rect.y + 28.0,
                self.rect.w - 2.0 * PAD,
                BAR_SPACE - 6.0,
            );
            machine_status::draw(
                out,
                bar,
                machine.tone(),
                &text,
                self.alert.alpha(self.reduced_motion),
                (px, py),
                self.size,
            );
        }
        if let (Some(page), Some(pick)) = (self.picker, machine.recipes()) {
            machine_recipe::draw_picker(
                out,
                reg,
                self.rect,
                &pick,
                &self.picker_query,
                page,
                (px, py),
            );
            return;
        }
        self.draw_side(machine, out);
        machine_recipe::draw_controls(out, self.origin, machine, (px, py), self.size);
        draw_pointer(out, reg, &self.panel, player.cursor, &stack_at, self.size);
        if let Some(h) = hint.or(face_hint) {
            let _ = FONT_MICRO;
            tooltip(out, &h, px, py, self.size);
        }
    }
}
