//! 三栏手柄焦点导航、窄屏右目录抽屉互斥开关与左/右栏方向键焦点移动。

use mw_items::{GroupMode, PlayerInv};

use crate::action::UiAction;
use crate::bookmark_rail::layout::RailHit;
use crate::draw::Rect;
use crate::input::{Button, Key, Modifiers, UiEvent};
use crate::keybinds::gamepad::NavDir;
use crate::layout_3col::Layout3Col;
use crate::lookup_dock::{DockMode, DockView, Placement};
use crate::machine::MachineModel;
use crate::pad_nav::{move_rect_focus, FocusColumn, PadActionMenu};
use crate::ui::{Data, Ui};
use crate::ui_audio::UiSound;
use crate::ui_pad_draw::{dock_targets, rail_targets};

fn nav_dir(key: Key) -> Option<NavDir> {
    match key {
        Key::Up => Some(NavDir::Up),
        Key::Down => Some(NavDir::Down),
        Key::Left => Some(NavDir::Left),
        Key::Right => Some(NavDir::Right),
        _ => None,
    }
}

impl Ui {
    /// 处理窄屏右侧目录抽屉开关按钮点击，并保证左/右抽屉严格互斥展开。
    pub(crate) fn handle_dock_drawer_toggle(
        &mut self,
        lay: Layout3Col,
        ev: &UiEvent,
    ) -> Option<Vec<UiAction>> {
        let toggle = lay.dock_toggle?;
        let (x, y) = self.dock.pointer;
        if let Some((Button::Left, _)) = ev.press_info() {
            if toggle.contains(x, y) {
                let next = !self.dock.drawer_open();
                self.dock.set_drawer_open(next);
                if next {
                    self.rail.set_drawer_open(false);
                }
                self.push_sound(UiSound::Toggle(next));
                return Some(vec![]);
            }
            if lay.dock_drawer
                && lay.right_dock.is_some_and(|r| !r.contains(x, y))
                && !lay.rail.contains(x, y)
            {
                self.dock.set_drawer_open(false);
                self.push_sound(UiSound::Back);
                return Some(vec![]);
            }
        }
        None
    }

    /// 处理三栏手柄焦点跃迁（`LB`/`RB`）、左栏/右栏方向键导航与无修饰键操作菜单。
    pub(crate) fn handle_three_col_pad(
        &mut self,
        lay: Layout3Col,
        place: Option<Placement>,
        ev: &UiEvent,
        data: &Data,
        player: &mut PlayerInv,
        machine: Option<&dyn MachineModel>,
    ) -> Option<Vec<UiAction>> {
        if let Some(actions) = self.handle_action_menu(ev, data, player, machine) {
            return Some(actions);
        }
        if self.dock.focus || self.dock.window.is_open() {
            return None;
        }
        let (key, _) = ev.key_info()?;
        if key == Key::ChainAutoCraft {
            let gid = self
                .rail
                .active_group_id(&self.bookmarks)
                .map(str::to_owned)
                .or_else(|| {
                    self.bookmarks
                        .groups
                        .iter()
                        .find(|g| g.mode == GroupMode::ChainMode)
                        .map(|g| g.id.clone())
                });
            return Some(gid.map_or_else(Vec::new, |g| self.chain_craft_group(&g, data, player)));
        }
        if key == Key::ContextMenu {
            self.col_nav.show_hint_bar = true;
            let items = self.build_pad_menu_items(data, player, machine);
            self.col_nav.action_menu = Some(PadActionMenu {
                anchor: self.dock.pointer,
                items,
                selected: 0,
            });
            self.push_sound(UiSound::Click);
            return Some(vec![]);
        }
        if matches!(key, Key::PrevPage | Key::NextPage) {
            let dir = if key == Key::PrevPage { -1 } else { 1 };
            let has_dock = place.is_some() || lay.dock_toggle.is_some();
            self.col_nav.column = self.col_nav.column.step(dir, true, has_dock);
            self.col_nav.show_hint_bar = true;
            if self.col_nav.column == FocusColumn::LeftRail && lay.rail.is_collapsed() {
                self.rail.set_drawer_open(true);
                self.dock.set_drawer_open(false);
            } else if self.col_nav.column == FocusColumn::RightDock && lay.dock_toggle.is_some() {
                self.dock.set_drawer_open(true);
                self.rail.set_drawer_open(false);
            }
            if self.col_nav.column != FocusColumn::LeftRail {
                self.rail.focused_hit = None;
            }
            self.sync_column_focus(data, player);
            self.push_sound(UiSound::Tab);
            return Some(vec![]);
        }
        match self.col_nav.column {
            FocusColumn::LeftRail => self.pad_left_rail(lay, key, data, player),
            FocusColumn::RightDock => self.pad_right_dock(place?, key, data, player),
            FocusColumn::Center => None,
        }
    }

    fn sync_column_focus(&mut self, data: &Data, player: &PlayerInv) {
        let Some(lay) = self.layout_3col() else {
            return;
        };
        match self.col_nav.column {
            FocusColumn::LeftRail => {
                if let Some(rl) = self
                    .rail
                    .current_layout(lay.rail, &self.bookmarks, self.touch)
                {
                    let targets = rail_targets(&rl);
                    let idx = self
                        .col_nav
                        .rail_focus
                        .unwrap_or(0)
                        .min(targets.len().saturating_sub(1));
                    if let Some((r, hit)) = targets.get(idx) {
                        self.col_nav.rail_focus = Some(idx);
                        self.rail.focused_hit = Some(hit.clone());
                        let pt = (r.x + r.w * 0.5, r.y + r.h * 0.5);
                        (self.rail.pointer, self.dock.pointer) = (pt, pt);
                    }
                }
            }
            FocusColumn::RightDock => {
                if let Some(place) = self.placement() {
                    let view = DockView {
                        items: data.items,
                        recipes: data.recipes,
                        inv: &player.inv,
                    };
                    let targets = dock_targets(&self.dock, place, view, &self.settings.bookmarks);
                    let idx = self
                        .col_nav
                        .dock_focus
                        .unwrap_or(0)
                        .min(targets.len().saturating_sub(1));
                    if let Some(r) = targets.get(idx) {
                        self.col_nav.dock_focus = Some(idx);
                        self.dock.pointer = (r.x + r.w * 0.5, r.y + r.h * 0.5);
                    }
                }
            }
            FocusColumn::Center => {}
        }
    }

    fn pad_left_rail(
        &mut self,
        lay: Layout3Col,
        key: Key,
        data: &Data,
        player: &mut PlayerInv,
    ) -> Option<Vec<UiAction>> {
        let rl = self
            .rail
            .current_layout(lay.rail, &self.bookmarks, self.touch)?;
        let targets = rail_targets(&rl);
        let rects: Vec<Rect> = targets.iter().map(|(r, _)| *r).collect();
        if let Some(dir) = nav_dir(key) {
            let next = move_rect_focus(&rects, self.col_nav.rail_focus, dir, 0);
            self.col_nav.rail_focus = next;
            if let Some((r, hit)) = next.and_then(|i| targets.get(i)) {
                self.rail.focused_hit = Some(hit.clone());
                let pt = (r.x + r.w * 0.5, r.y + r.h * 0.5);
                (self.rail.pointer, self.dock.pointer) = (pt, pt);
                self.push_sound(UiSound::Tick);
            }
            return Some(vec![]);
        }
        let hit = targets.get(self.col_nav.rail_focus?)?.1.clone();
        match key {
            Key::Enter => {
                let out = self.rail.activate_hit(
                    hit,
                    Button::Left,
                    Modifiers::NONE,
                    &mut self.bookmarks,
                    false,
                );
                if let Some(lk) = out.lookup {
                    self.apply_rail_lookup(lk, data, &player.inv);
                }
                let mut actions = out.actions;
                if let Some(trigger) = out.chain_craft {
                    actions.extend(self.trigger_rail_chain(trigger, data, player));
                }
                if out.changed {
                    actions.push(UiAction::BookmarksChanged);
                }
                Some(actions)
            }
            Key::Tab => {
                if let RailHit::EntryRow(gid, ei) = hit {
                    if let Some(id) = self
                        .bookmarks
                        .group(&gid)
                        .and_then(|g| g.entries.get(ei))
                        .and_then(|e| data.items.id(e.item_key()))
                    {
                        self.dock.show(id, DockMode::HowToMake);
                        self.push_sound(UiSound::Click);
                        return Some(vec![]);
                    }
                }
                None
            }
            _ => None,
        }
    }

    fn pad_right_dock(
        &mut self,
        place: Placement,
        key: Key,
        data: &Data,
        player: &mut PlayerInv,
    ) -> Option<Vec<UiAction>> {
        let view = DockView {
            items: data.items,
            recipes: data.recipes,
            inv: &player.inv,
        };
        let targets = dock_targets(&self.dock, place, view, &self.settings.bookmarks);
        if let Some(dir) = nav_dir(key) {
            let next = move_rect_focus(&targets, self.col_nav.dock_focus, dir, 0);
            self.col_nav.dock_focus = next;
            if let Some(r) = next.and_then(|i| targets.get(i)) {
                self.dock.pointer = (r.x + r.w * 0.5, r.y + r.h * 0.5);
                self.push_sound(UiSound::Tick);
            }
            return Some(vec![]);
        }
        if matches!(key, Key::Enter | Key::Tab) {
            let r = *targets.get(self.col_nav.dock_focus?)?;
            self.dock.pointer = (r.x + r.w * 0.5, r.y + r.h * 0.5);
            let ev = UiEvent::Press {
                button: Button::Left,
                shift: false,
            };
            return self.dock.event(
                place,
                &ev,
                view,
                &mut self.settings.bookmarks,
                &mut self.bookmarks,
            );
        }
        None
    }
}
