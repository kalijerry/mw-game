//! 设置页的点击处理、分段/滑块步进与网格焦点导航。

use super::layout::Geometry;
use super::sections::{control_kind, lock_reason, ControlKind};
use super::segmented::{apply_segmented, segmented_options};
use super::{Cell, Entry, Outcome, SettingsPage, TABS};
use crate::draw::Rect;
use crate::keybinds::gamepad::{GridFocus, NavDir};
use crate::settings::{Field, Settings};
use crate::ui_audio::UiSound;
use crate::widgets::{nav_grid, segment_rects};

/// 切换布尔/枚举设置项，并在切换语言时同步当前本地化器。
pub(crate) fn apply_toggle(field: Field, s: &mut Settings) {
    s.toggle(field);
    if field == Field::Language {
        crate::i18n::sync_locale(&s.locale);
    }
}

impl SettingsPage {
    /// 切到“界面”页签。
    pub(crate) fn show_interface(&mut self) {
        self.tab = super::interface_rows::TAB;
        self.picture.close();
        self.scroll_px = 0.;
    }

    pub(super) fn press(&mut self, g: &Geometry, at: (f32, f32), s: &mut Settings) -> Outcome {
        self.focus = None;
        if g.done.contains(at.0, at.1) {
            self.picture.close();
            self.sounds.push(UiSound::Back);
            return Outcome::Done;
        }
        if let Some(i) = g.tabs.iter().position(|r| r.contains(at.0, at.1)) {
            if self.tab != i || self.picture.sub.is_some() {
                self.picture.close();
                self.tab = i;
                self.scroll_px = 0.0;
                self.sounds.push(UiSound::Tab);
            }
            return Outcome::None;
        }
        let entries = self.entries(s);
        if let Some(t) = self
            .track(g, &entries)
            .filter(|t| Rect::new(t.x - 4.0, t.y, t.w + 8.0, t.h).contains(at.0, at.1))
        {
            self.bar_drag = true;
            self.drag_to(g, &entries, at.1, t);
            return Outcome::None;
        }
        if !g.viewport.contains(at.0, at.1) {
            return Outcome::None;
        }
        let hit = (0..entries.len()).find(|&i| {
            self.cell_rect_in(g, &entries, i)
                .is_some_and(|r| r.contains(at.0, at.1))
        });
        let Some(idx) = hit else {
            return Outcome::None;
        };
        let cell_r = self.cell_rect_in(g, &entries, idx).unwrap();
        match &entries[idx] {
            Entry::Cell(Cell::Keys) => {
                self.sounds.push(UiSound::Click);
                Outcome::OpenKeys
            }
            Entry::Cell(Cell::PadBinds) => {
                self.sounds.push(UiSound::Click);
                Outcome::OpenPadBinds
            }
            Entry::Cell(Cell::SoundMute) => {
                self.sounds.push(UiSound::Click);
                Outcome::OpenSoundMute
            }
            Entry::Cell(Cell::PerfTest) => {
                self.sounds.push(UiSound::Click);
                Outcome::OpenPerf
            }
            Entry::Cell(Cell::ShaderPacks) => {
                self.sounds.push(UiSound::Click);
                Outcome::OpenShaderPacks
            }
            Entry::Cell(Cell::Pic(pic)) => self.press_pic(*pic, cell_r, at, s),
            Entry::Cell(Cell::Field(f)) if lock_reason(*f, s).is_some() => {
                self.sounds.push(UiSound::Denied);
                Outcome::None
            }
            Entry::Cell(Cell::Field(f)) => match control_kind(*f) {
                ControlKind::Toggle => {
                    apply_toggle(*f, s);
                    self.sounds.push(UiSound::Toggle(s.fraction(*f) >= 0.5));
                    Outcome::Changed
                }
                ControlKind::Segmented => {
                    if let Some((labels, cur)) = segmented_options(*f, s) {
                        let seg_r = Self::segmented_rect(cell_r);
                        let rects = segment_rects(seg_r, labels.len());
                        let next = if matches!(*f, Field::GraphicsBackend | Field::UpscaleMethod) {
                            // 重启项只响应明确的选项点击。
                            let Some(hit) = rects.iter().position(|r| r.contains(at.0, at.1))
                            else {
                                return Outcome::None;
                            };
                            hit
                        } else if at.1 < seg_r.y {
                            (cur + 1) % labels.len()
                        } else {
                            let hit = rects
                                .iter()
                                .position(|r| at.0 >= r.x && at.0 < r.right())
                                .unwrap_or((cur + 1) % labels.len());
                            if labels.len() == 2 && hit == cur {
                                (cur + 1) % 2
                            } else {
                                hit
                            }
                        };
                        if apply_segmented(*f, next, s) {
                            self.sounds.push(UiSound::Tab);
                            return Outcome::Changed;
                        }
                    }
                    Outcome::None
                }
                ControlKind::Slider => {
                    let f = *f;
                    self.dragging = Some(f);
                    self.slider_bucket = None;
                    self.apply_slider(g, f, at.0, s);
                    Outcome::Changed
                }
            },
            Entry::Device(dev) => {
                s.output_device = dev.clone();
                self.audio_notice = None;
                self.sounds.push(UiSound::Click);
                Outcome::Changed
            }
        }
    }

    /// 左右方向键：单列聚焦在分段/滑块上时直接调值，否则在网格列间移动焦点。
    pub(super) fn step_or_nav(
        &mut self,
        size: (f32, f32),
        dir: NavDir,
        s: &mut Settings,
    ) -> Outcome {
        let g = self.geo(size, s);
        if g.cols == 1 {
            if let Some(f) = self.focus {
                let entries = self.entries(s);
                if let Some(Entry::Cell(Cell::Pic(pic))) = entries.get(f.index) {
                    return self.step_pic(*pic, if dir == NavDir::Left { -1 } else { 1 }, s);
                }
                if let Some(Entry::Cell(Cell::Field(field))) = entries.get(f.index) {
                    if lock_reason(*field, s).is_some() {
                        self.sounds.push(UiSound::Denied);
                        return Outcome::None;
                    }
                    let delta: isize = if dir == NavDir::Left { -1 } else { 1 };
                    match control_kind(*field) {
                        ControlKind::Segmented => {
                            if let Some((labels, cur)) = segmented_options(*field, s) {
                                let next = ((cur as isize + delta)
                                    .rem_euclid(labels.len() as isize))
                                    as usize;
                                if apply_segmented(*field, next, s) {
                                    self.sounds.push(UiSound::Tab);
                                    return Outcome::Changed;
                                }
                            }
                            return Outcome::None;
                        }
                        ControlKind::Slider => {
                            // 离散材质档位按整档移动，通用步长会被舍回原值。
                            let step = match field {
                                Field::BlockPack => 1.0,
                                Field::TextureSize => 1.0 / (s.block_pack.sizes().len() - 1) as f32,
                                _ => 0.05,
                            };
                            let next = s.fraction(*field) + delta as f32 * step;
                            s.set_fraction(*field, next);
                            self.record_slider_tick(*field, s.fraction(*field));
                            return Outcome::Changed;
                        }
                        ControlKind::Toggle => {}
                    }
                }
            }
        }
        self.nav(size, dir, s);
        Outcome::None
    }

    /// 相对切换设置页签并把焦点放在新页签首个控件上。
    pub fn switch_tab(&mut self, size: (f32, f32), delta: isize, s: &Settings) {
        self.hovered = None;
        let len = TABS.len() as isize;
        let next = ((self.tab as isize + delta).rem_euclid(len)) as usize;
        self.picture.close();
        if next != self.tab {
            self.tab = next;
            self.sounds.push(UiSound::Tab);
        }
        self.scroll_px = 0.0;
        let g = self.geo(size, s);
        self.focus = Some(GridFocus::new(g.cols, self.entries(s).len(), true));
    }

    /// 按方向移动当前页网格焦点，并自动滚动以确保焦点行在视口内。
    pub fn nav(&mut self, size: (f32, f32), dir: NavDir, s: &Settings) -> usize {
        self.hovered = None;
        let g = self.geo(size, s);
        let entries = self.entries(s);
        let len = entries.len();
        let focus = self
            .focus
            .get_or_insert_with(|| GridFocus::new(g.cols, len, true));
        let idx = nav_grid(focus, g.cols, len, true, dir);
        self.ensure_entry_visible(&g, &entries, idx);
        idx
    }

    /// 激活当前焦点控件：开关翻转、分段循环、设备项切换、子页按钮打开子页。
    pub fn confirm_focus(&mut self, s: &mut Settings) -> Outcome {
        let Some(f) = self.focus else {
            return Outcome::None;
        };
        let entries = self.entries(s);
        match entries.get(f.index) {
            Some(Entry::Cell(Cell::Keys)) => {
                self.sounds.push(UiSound::Click);
                Outcome::OpenKeys
            }
            Some(Entry::Cell(Cell::PadBinds)) => {
                self.sounds.push(UiSound::Click);
                Outcome::OpenPadBinds
            }
            Some(Entry::Cell(Cell::SoundMute)) => {
                self.sounds.push(UiSound::Click);
                Outcome::OpenSoundMute
            }
            Some(Entry::Cell(Cell::PerfTest)) => {
                self.sounds.push(UiSound::Click);
                Outcome::OpenPerf
            }
            Some(Entry::Cell(Cell::ShaderPacks)) => {
                self.sounds.push(UiSound::Click);
                Outcome::OpenShaderPacks
            }
            Some(Entry::Cell(Cell::Pic(pic))) => self.activate_pic(*pic, s),
            Some(Entry::Cell(Cell::Field(field))) if lock_reason(*field, s).is_some() => {
                self.sounds.push(UiSound::Denied);
                Outcome::None
            }
            Some(Entry::Cell(Cell::Field(field))) => match control_kind(*field) {
                ControlKind::Toggle => {
                    apply_toggle(*field, s);
                    self.sounds.push(UiSound::Toggle(s.fraction(*field) >= 0.5));
                    Outcome::Changed
                }
                ControlKind::Segmented => {
                    if let Some((labels, cur)) = segmented_options(*field, s) {
                        let next = (cur + 1) % labels.len();
                        if apply_segmented(*field, next, s) {
                            self.sounds.push(UiSound::Tab);
                            return Outcome::Changed;
                        }
                    }
                    Outcome::None
                }
                ControlKind::Slider => Outcome::None,
            },
            Some(Entry::Device(dev)) => {
                s.output_device = dev.clone();
                self.audio_notice = None;
                self.sounds.push(UiSound::Click);
                Outcome::Changed
            }
            None => Outcome::None,
        }
    }
}
