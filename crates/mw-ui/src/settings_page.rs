//! 设置页：分组分区、Toggle 开关、分段选择器、刻度滑块与固定上下文说明栏。
//!
//! 桌面 `Standard`/`Wide` 断点使用左侧带图标导航栏，`Compact` 窄屏自动切顶部页签与单列。

use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::keybinds::gamepad::{GridFocus, NavDir};
use crate::settings::{Field, Settings, HEAVY_VIEW_CHUNKS};
use crate::ui_audio::UiSound;
use crate::widgets::{TOGGLE_HEIGHT, TOGGLE_WIDTH};

mod draw;
mod entry_draw;
mod interface_rows;
mod layout;
mod minimap_rows;
mod nav;
mod sections;
mod segmented;
#[cfg(test)]
mod tests;

use layout::{build_rows, geometry, is_audio_tab, label, FormRow, Geometry, BAR_W, GAP, ROW_H};
pub use layout::{Cell, TABS};

/// 设置页中的一个实际条目：静态控件或声音页动态列出的输出设备选项。
#[derive(Clone, Debug, PartialEq, Eq)]
enum Entry {
    Cell(Cell),
    /// 输出设备选项；`None` 表示系统默认设备。
    Device(Option<String>),
}

/// 一次输入的结果，由菜单转成动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// 没有需要上报的变化。
    None,
    /// 设置变了。
    Changed,
    /// 点了“完成”或按了 Esc。
    Done,
    /// 点了“按键设置…”。
    OpenKeys,
    /// 点了“手柄按键…”。
    OpenPadBinds,
    /// 点了“性能测试…”。
    OpenPerf,
}

/// 设置页的状态：当前页签、滚动像素偏移、正在拖的控件、网格焦点、悬停项与音频设备状态。
#[derive(Debug, Default)]
pub struct SettingsPage {
    tab: usize,
    /// 垂直滚动像素偏移。
    scroll_px: f32,
    dragging: Option<Field>,
    slider_bucket: Option<(Field, i32)>,
    bar_drag: bool,
    focus: Option<GridFocus>,
    hovered: Option<usize>,
    audio_devices: Vec<String>,
    audio_notice: Option<String>,
    sounds: Vec<UiSound>,
}

impl SettingsPage {
    /// 取出并清空待播放的设置页音效事件队列。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    /// 把 0..=1 的滑条比例量化为整数百分比分桶，仅跨桶时发出刻度轻响。
    fn record_slider_tick(&mut self, field: Field, frac: f32) {
        let bucket = (frac.clamp(0.0, 1.0) * 100.0).round() as i32;
        if self.slider_bucket != Some((field, bucket)) {
            self.slider_bucket = Some((field, bucket));
            self.sounds.push(UiSound::Tick);
        }
    }

    /// 更新声音页列出的可用输出设备名称列表。
    pub fn set_audio_devices(&mut self, devices: Vec<String>) {
        self.audio_devices = devices;
    }

    /// 设置声音页底部的设备切换或错误提示；`None` 表示清除。
    pub fn set_audio_notice(&mut self, notice: Option<String>) {
        self.audio_notice = notice;
    }

    fn geo(&self, size: (f32, f32), _s: &Settings) -> Geometry {
        geometry(size)
    }

    /// 声音页错误提示，或画面页视距/超分警示。
    fn notice(&self, s: &Settings) -> Option<String> {
        if is_audio_tab(self.tab) {
            return self.audio_notice.clone();
        }
        let has_view = self.cells().contains(&Cell::Field(Field::RenderDistance));
        let key = match () {
            () if !has_view => return None,
            () if s.upscale.ai_active() => "settings.view.ai",
            () if s.render_distance > HEAVY_VIEW_CHUNKS => "settings.view.heavy",
            () if s.upscale.blurry() => "settings.view.blurry",
            () => return None,
        };
        Some(crate::i18n::tr(key))
    }

    fn cells(&self) -> &'static [Cell] {
        TABS[self.tab].1
    }

    fn entries(&self, s: &Settings) -> Vec<Entry> {
        let mut out: Vec<Entry> = self.cells().iter().copied().map(Entry::Cell).collect();
        if is_audio_tab(self.tab) {
            out.push(Entry::Device(None));
            for name in &self.audio_devices {
                out.push(Entry::Device(Some(name.clone())));
            }
            if let Some(cur) = s.output_device.as_deref() {
                if !self.audio_devices.iter().any(|d| d == cur) {
                    out.push(Entry::Device(Some(cur.to_owned())));
                }
            }
        }
        out
    }

    fn content_height(&self, g: &Geometry, entries: &[Entry]) -> f32 {
        build_rows(self.tab, entries, g.cols).2
    }

    fn max_scroll_px(&self, g: &Geometry, entries: &[Entry]) -> f32 {
        (self.content_height(g, entries) - g.viewport.h).max(0.0)
    }

    fn clamped_scroll(&self, g: &Geometry, entries: &[Entry]) -> f32 {
        self.scroll_px.clamp(0.0, self.max_scroll_px(g, entries))
    }

    /// 计算条目 `i` 在屏幕坐标中的矩形；完全滚出视口时返回 `None`。
    fn cell_rect_in(&self, g: &Geometry, entries: &[Entry], i: usize) -> Option<Rect> {
        let (rows, offsets, _) = build_rows(self.tab, entries, g.cols);
        let scroll = self.clamped_scroll(g, entries);
        for (row, &off) in rows.iter().zip(offsets.iter()) {
            let FormRow::Items(items) = row else { continue };
            let Some(col) = items.iter().position(|&idx| idx == i) else {
                continue;
            };
            let y = g.viewport.y + off - scroll;
            let h = ROW_H - 4.0;
            if y + h <= g.viewport.y || y >= g.viewport.bottom() {
                return None;
            }
            let w = if items.len() == 1 && matches!(entries.get(i), Some(Entry::Device(_))) {
                g.viewport.w
            } else {
                g.cell_w
            };
            return Some(Rect::new(
                g.viewport.x + col as f32 * (g.cell_w + GAP),
                y,
                w,
                h,
            ));
        }
        None
    }

    fn slider(cell: Rect) -> Rect {
        Rect::new(cell.x + 6.0, cell.y + 23.0, (cell.w - 12.0).max(24.0), 8.0)
    }

    fn segmented_rect(cell: Rect) -> Rect {
        Rect::new(cell.x + 4.0, cell.y + 18.0, (cell.w - 8.0).max(40.0), 18.0)
    }

    fn toggle_rect(cell: Rect) -> Rect {
        Rect::new(
            cell.right() - TOGGLE_WIDTH - 6.0,
            cell.y + (cell.h - TOGGLE_HEIGHT) * 0.5,
            TOGGLE_WIDTH,
            TOGGLE_HEIGHT,
        )
    }

    /// 滚动条轨道；不需要滚动时返回 `None`。
    fn track(&self, g: &Geometry, entries: &[Entry]) -> Option<Rect> {
        (self.max_scroll_px(g, entries) > 0.5)
            .then(|| Rect::new(g.viewport.right() + 4.0, g.viewport.y, BAR_W, g.viewport.h))
    }

    fn drag_to(&mut self, g: &Geometry, entries: &[Entry], y: f32, track: Rect) {
        let max = self.max_scroll_px(g, entries);
        let t = ((y - track.y) / track.h).clamp(0.0, 1.0);
        self.scroll_px = t * max;
    }

    fn apply_slider(&mut self, g: &Geometry, f: Field, x: f32, s: &mut Settings) {
        let entries = self.entries(s);
        let i = entries
            .iter()
            .position(|e| *e == Entry::Cell(Cell::Field(f)));
        if let Some(r) = i.and_then(|i| self.cell_rect_in(g, &entries, i)) {
            let bar = Self::slider(r);
            s.set_fraction(f, (x - bar.x) / bar.w);
            self.record_slider_tick(f, s.fraction(f));
        }
    }

    fn ensure_entry_visible(&mut self, g: &Geometry, entries: &[Entry], target: usize) {
        let (rows, offsets, _) = build_rows(self.tab, entries, g.cols);
        for (row, &off) in rows.iter().zip(offsets.iter()) {
            if let FormRow::Items(items) = row {
                if items.contains(&target) {
                    if off < self.scroll_px {
                        self.scroll_px = off;
                    } else if off + ROW_H > self.scroll_px + g.viewport.h {
                        self.scroll_px = (off + ROW_H - g.viewport.h).max(0.0);
                    }
                    self.scroll_px = self.scroll_px.clamp(0.0, self.max_scroll_px(g, entries));
                    break;
                }
            }
        }
    }

    /// 处理一次输入。`pointer` 是最近的鼠标位置。
    pub fn event(
        &mut self,
        size: (f32, f32),
        pointer: (f32, f32),
        ev: &UiEvent,
        s: &mut Settings,
    ) -> Outcome {
        let g = self.geo(size, s);
        let entries = self.entries(s);
        match *ev {
            UiEvent::Move { x, y } => {
                self.hovered = if g.viewport.contains(x, y) {
                    (0..entries.len()).find(|&i| {
                        self.cell_rect_in(&g, &entries, i)
                            .is_some_and(|r| r.contains(x, y))
                    })
                } else {
                    None
                };
                if self.bar_drag {
                    if let Some(t) = self.track(&g, &entries) {
                        self.drag_to(&g, &entries, y, t);
                    }
                } else if let Some(f) = self.dragging {
                    self.apply_slider(&g, f, x, s);
                    return Outcome::Changed;
                }
                Outcome::None
            }
            UiEvent::Release { .. } => {
                self.dragging = None;
                self.slider_bucket = None;
                self.bar_drag = false;
                Outcome::None
            }
            UiEvent::Scroll(d) => {
                let max = self.max_scroll_px(&g, &entries);
                self.scroll_px = (self.scroll_px + d as f32 * ROW_H).clamp(0.0, max);
                Outcome::None
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => self.press(&g, pointer, s),
            UiEvent::Key(Key::Up) => {
                self.nav(size, NavDir::Up, s);
                Outcome::None
            }
            UiEvent::Key(Key::Down) => {
                self.nav(size, NavDir::Down, s);
                Outcome::None
            }
            UiEvent::Key(Key::Left) => self.step_or_nav(size, NavDir::Left, s),
            UiEvent::Key(Key::Right) => self.step_or_nav(size, NavDir::Right, s),
            UiEvent::Key(Key::Enter) => self.confirm_focus(s),
            UiEvent::Key(Key::Tab | Key::NextPage) => {
                self.switch_tab(size, 1, s);
                Outcome::None
            }
            UiEvent::Key(Key::PrevPage) => {
                self.switch_tab(size, -1, s);
                Outcome::None
            }
            _ => Outcome::None,
        }
    }
}
