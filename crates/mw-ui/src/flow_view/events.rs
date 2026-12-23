//! 流程图的输入：拖动、缩放、展开、模式切换、扁平 BOM 交互与节点原地配方切换。

use mw_items::flow::Node;
use mw_items::Inventory;

use super::bom_list::{filter_button_rect, list_viewport};
use super::draw::screen;
use super::layout::CARD_W;
use super::picker::RecipePicker;
use super::{Camera, FlowView, Scene, ViewMode, COUNTS, HEADER};
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::ui_audio::UiSound;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Control {
    Back,
    ChainCraft,
    ViewMode,
    ReuseHeld,
    Fewer,
    More,
    All,
    Fit,
    Close,
}

/// 顶栏右侧的按钮。
pub(super) fn buttons(size: (f32, f32), back: bool, mode: ViewMode) -> Vec<(Control, Rect)> {
    let mut right = size.0 - 8.0;
    let mut out = Vec::new();
    let tree = mode == ViewMode::Tree;
    let spec = [
        (Control::Close, 24.0, true),
        (Control::Fit, 58.0, tree),
        (Control::All, 68.0, tree),
        (Control::More, 24.0, true),
        (Control::Fewer, 24.0, true),
        (Control::ReuseHeld, 108.0, true),
        (Control::ViewMode, 78.0, true),
        (Control::ChainCraft, 74.0, true),
        (Control::Back, 48.0, back),
    ];
    for (c, w, show) in spec {
        if show {
            right -= w;
            out.push((c, Rect::new(right, 11.0, w, 24.0)));
            right -= 5.0;
        }
    }
    out
}

pub(super) struct CardParts {
    pub icon: Rect,
    pub toggle: Rect,
}

pub(super) fn card_parts(r: Rect) -> CardParts {
    CardParts {
        icon: Rect::new(r.x + 8.0, r.y + 22.0, 28.0, 28.0),
        toggle: Rect::new(r.x - 9.0, r.y + r.h / 2.0 - 9.0, 18.0, 18.0),
    }
}

impl FlowView {
    pub(super) fn switch_rect(&self, node: &Node, r: Rect) -> Option<Rect> {
        let ways = self.book.ways(node.res).len();
        let choice = ways > 1 || (ways == 1 && self.book.default_way(node.res).is_none());
        choice.then(|| Rect::new(r.x + CARD_W - 50.0, r.y + 3.0, 46.0, 15.0))
    }

    fn world(&self, c: Camera) -> (f32, f32) {
        (
            (self.pointer.0 - c.x) / c.zoom,
            (self.pointer.1 - c.y) / c.zoom,
        )
    }

    pub(super) fn card_at(&self, s: &Scene) -> Option<usize> {
        if self.pointer.1 < HEADER || self.drag.is_some() {
            return None;
        }
        let (x, y) = self.world(s.camera);
        s.layout
            .cards
            .iter()
            .find(|(_, r)| r.contains(x, y))
            .map(|c| c.0)
    }

    /// 返回 `true` 表示关掉流程图。
    pub(crate) fn event(&mut self, ev: &UiEvent, inv: &Inventory) -> bool {
        match *ev {
            UiEvent::Press { shift, .. } | UiEvent::DoubleClick { shift } => {
                self.shift_held = shift
            }
            UiEvent::PressMod { mods, .. }
            | UiEvent::KeyMod { mods, .. }
            | UiEvent::ScrollMod { mods, .. } => self.shift_held = mods.shift,
            _ => {}
        }
        match ev.legacy() {
            UiEvent::Key(Key::Escape) if self.picker.is_some() => {
                self.picker = None;
                self.sounds.push(UiSound::Back);
            }
            UiEvent::Key(Key::Escape | Key::Inventory | Key::Recipes) => {
                self.sounds.push(UiSound::Back);
                return true;
            }
            UiEvent::Key(Key::ChainAutoCraft) => {
                self.pending_chain = Some(mw_items::craft_plan::ChainModeKind::Once);
            }
            UiEvent::Key(Key::Backspace) => self.go_back(),
            UiEvent::Key(k) if self.pad_key(k, inv) => {}
            UiEvent::Move { x, y } => {
                if let (Some(from), Some(c)) = (self.drag, self.camera.as_mut()) {
                    (c.x, c.y, self.drag) = (c.x + x - from.0, c.y + y - from.1, Some((x, y)));
                }
                self.pointer = (x, y);
            }
            UiEvent::Release { .. } => self.drag = None,
            UiEvent::Scroll(d) => self.handle_scroll(d, inv),
            UiEvent::Press { button, .. } => return self.press(button, inv),
            _ => {}
        }
        false
    }

    fn handle_scroll(&mut self, d: i32, inv: &Inventory) {
        if self.view_mode == ViewMode::FlatBom {
            let vp = list_viewport(self.size);
            self.bom_list.scroll_by(d, vp.h * 4.0, vp.h);
            return;
        }
        let mut c = self.scene(inv).camera;
        let (wx, wy) = self.world(c);
        c.zoom = (c.zoom * if d < 0 { 1.15 } else { 1.0 / 1.15 }).clamp(0.2, 2.5);
        (c.x, c.y) = (self.pointer.0 - wx * c.zoom, self.pointer.1 - wy * c.zoom);
        self.camera = Some(c);
    }

    fn go_back(&mut self) {
        if let Some(res) = self.back.pop() {
            self.retarget(res);
            self.sounds.push(UiSound::Back);
        }
    }

    fn press(&mut self, button: Button, inv: &Inventory) -> bool {
        let (px, py) = self.pointer;
        if let Some(picker) = self.picker.take() {
            let snd = picker.apply(
                &self.book,
                self.size,
                (px, py),
                &mut self.choices,
                &mut self.preferred,
                &mut self.preferred_dirty,
            );
            self.sounds.push(snd);
            return false;
        }
        if py < HEADER {
            let hit = buttons(self.size, !self.back.is_empty(), self.view_mode)
                .into_iter()
                .find(|(_, r)| r.contains(px, py));
            return hit.is_some_and(|(c, _)| self.control(c, inv));
        }
        if self.view_mode == ViewMode::FlatBom {
            if button == Button::Left && filter_button_rect(self.size).contains(px, py) {
                let on = self.bom_list.toggle_filter();
                self.sounds.push(UiSound::Toggle(on));
            }
            return false;
        }
        let s = self.scene(inv);
        let (x, y) = self.world(s.camera);
        for &(at, r) in &s.layout.cards {
            let node = &s.graph.nodes[at];
            if !node.inputs.is_empty() && card_parts(r).toggle.contains(x, y) {
                self.toggle(&s, at, r);
                return false;
            }
            if !r.contains(x, y) {
                continue;
            }
            if button == Button::Right {
                if node.res != self.target {
                    self.back.push(self.target);
                    self.retarget(node.res);
                    self.sounds.push(UiSound::Click);
                }
                return false;
            }
            if !self.book.ways(node.res).is_empty() {
                let on = screen(s.camera, r);
                self.picker = Some(RecipePicker {
                    res: node.res,
                    item_key: self.book.res_key(node.res).to_owned(),
                    anchor: (on.x, on.bottom() + 4.0),
                    current: node.way,
                });
                self.sounds.push(UiSound::Click);
                return false;
            }
        }
        (self.camera, self.drag) = (Some(s.camera), Some(self.pointer));
        false
    }

    fn toggle(&mut self, s: &Scene, at: usize, r: Rect) {
        let res = s.graph.nodes[at].res;
        if self.all {
            self.toggled.clear();
            let shut = self.expanded(&s.graph);
            self.all = false;
            let now = self.expanded(&s.graph);
            for (i, n) in s.graph.nodes.iter().enumerate() {
                if shut[i] != now[i] {
                    self.toggled.insert(n.res);
                }
            }
        }
        let added = !self.toggled.remove(&res);
        if added {
            self.toggled.insert(res);
        }
        self.sounds.push(UiSound::Toggle(added));
        self.keep(s, at, r);
    }

    fn keep(&mut self, before: &Scene, at: usize, r: Rect) {
        let res = before.graph.nodes[at].res;
        let mut c = before.camera;
        self.camera = Some(c);
        let graph = self.graph(&Inventory::new(0));
        let layout = super::layout::layout(&graph, &self.expanded(&graph));
        if let Some(&(_, n)) = layout.cards.iter().find(|k| graph.nodes[k.0].res == res) {
            (c.x, c.y) = (c.x + (r.x - n.x) * c.zoom, c.y + (r.y - n.y) * c.zoom);
            self.camera = Some(c);
        }
    }

    fn control(&mut self, control: Control, inv: &Inventory) -> bool {
        let now = COUNTS.iter().position(|&n| n == self.count).unwrap_or(0);
        match control {
            Control::Close => {
                self.sounds.push(UiSound::Back);
                return true;
            }
            Control::Back => self.go_back(),
            Control::ChainCraft => {
                use mw_items::craft_plan::ChainModeKind::{MaxExecutable, Once};
                self.pending_chain = Some(if self.shift_held { MaxExecutable } else { Once });
            }
            Control::ViewMode => {
                self.view_mode = match self.view_mode {
                    ViewMode::Tree => ViewMode::FlatBom,
                    ViewMode::FlatBom => ViewMode::Tree,
                };
                self.picker = None;
                self.sounds.push(UiSound::Tab);
            }
            Control::ReuseHeld => {
                self.reuse_held = !self.reuse_held;
                self.sounds.push(UiSound::Toggle(self.reuse_held));
            }
            Control::Fewer | Control::More => {
                let idx = if control == Control::Fewer {
                    now.saturating_sub(1)
                } else {
                    (now + 1).min(COUNTS.len() - 1)
                };
                let next = COUNTS[idx];
                self.sounds.push(if next != self.count {
                    UiSound::Click
                } else {
                    UiSound::Denied
                });
                self.count = next;
            }
            Control::All => {
                (self.all, self.camera) = (!self.all, None);
                self.toggled.clear();
                self.sounds.push(UiSound::Toggle(self.all));
            }
            Control::Fit => {
                self.camera = Some(self.fit(&self.scene(inv).layout, 0.2));
                self.sounds.push(UiSound::Click);
            }
        }
        false
    }
}
