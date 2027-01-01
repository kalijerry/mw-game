//! 画质与镜头子页的点击、绘制和说明文字。

use super::layout::Geometry;
use super::picture::{lock_key, note_key};
use super::picture_cells::name;
use super::picture_grade::wheel;
pub(super) use super::picture_status::{field_title, reset_notice};
use super::picture_values::{choices, knob_value, range};
use super::sections::EffectBadge;
use super::*;
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::i18n::{tr, tr_args};
use crate::skin::Look;
use crate::tokens::{Radius, FONT_BODY, FONT_CAPTION};
use crate::widgets::{
    draw_button, draw_focus_ring, draw_segmented, segment_rects, slider_with_ticks, ButtonOptions,
    ButtonState, ButtonVariant, SegmentedState,
};

pub(super) fn value_text(pic: Pic, s: &Settings) -> String {
    if let Some((labels, sel)) = choices(pic, s) {
        return tr(labels[sel]);
    }
    let Pic::Knob(k) = pic else {
        return String::new();
    };
    let v = knob_value(k, s);
    match k {
        Knob::Exposure => format!("{v:+.2} EV"),
        Knob::Focus if v <= 0.0 => tr("settings.val.auto"),
        Knob::Focus
        | Knob::Water(super::picture_water::WaterKnob::Optics(
            super::picture_water_optics::Optic::Range,
        )) => tr_args("picture.val.blocks", &[("count", &v.to_string())]),
        Knob::Camera(c) => super::picture_camera::value_text(c, s),
        Knob::Clouds(l) => super::picture_clouds::value_text(l, s),
        Knob::Gi(l) => super::picture_gi::value_text(l, s),
        Knob::Grade(g) => g.format(v),
        Knob::Look(l) => super::picture_look::value_text(l, s),
        Knob::Materials(l) => super::picture_materials::value_text(l, s),
        Knob::Tape(t) => super::picture_analog::value_text(t, s),
        Knob::OpticsLens(o) => super::picture_optics::value_text(o, s),
        Knob::Sky(k) => k.text(v),
        _ => format!("{}%", (v * 100.0).round()),
    }
}

fn is_button(pic: Pic) -> bool {
    matches!(
        pic,
        Pic::Compare | Pic::Open(_) | Pic::Back | Pic::Apply | Pic::Undo | Pic::Reset(_)
    )
}

impl SettingsPage {
    pub(super) fn press_pic(
        &mut self,
        pic: Pic,
        cell: Rect,
        at: (f32, f32),
        s: &mut Settings,
    ) -> Outcome {
        let changed = if pic == Pic::Tabs {
            let rects = segment_rects(Self::segmented_rect(cell), 4);
            if let Some(n) = rects.iter().position(|r| r.contains(at.0, at.1)) {
                self.run_pic(pic, n as isize - self.picture.section as isize, s);
            }
            false
        } else if is_button(pic) {
            self.run_pic(pic, 1, s)
        } else if let Some((labels, _)) = choices(pic, s) {
            let rects = segment_rects(Self::segmented_rect(cell), labels.len());
            match rects.iter().position(|r| r.contains(at.0, at.1)) {
                Some(n) => self.pick_pic(pic, n, s),
                None => false,
            }
        } else if let Pic::Knob(k) = pic {
            if lock_key(&self.picture, pic, s).is_some() {
                self.sounds.push(UiSound::Denied);
                return Outcome::None;
            }
            let on_wheel = wheel(k, cell).is_some_and(|w| at.0 < w.inset(cell).x);
            self.picture.drag = Some((k, on_wheel));
            self.adjust_knob(k, on_wheel, cell, at, s)
        } else {
            false
        };
        outcome(changed)
    }

    fn adjust_knob(
        &mut self,
        k: Knob,
        on_wheel: bool,
        mut r: Rect,
        at: (f32, f32),
        s: &mut Settings,
    ) -> bool {
        if let Some(w) = wheel(k, r) {
            if on_wheel {
                return w.set(at, &mut s.look.grade);
            }
            r = w.inset(r);
        }
        let bar = Self::slider(r);
        self.slide_knob(k, (at.0 - bar.x) / bar.w, s)
    }

    pub(super) fn drag_knob(
        &mut self,
        g: &Geometry,
        (k, on_wheel): (Knob, bool),
        at: (f32, f32),
        s: &mut Settings,
    ) -> Outcome {
        let entries = self.entries(s);
        let cell = entries
            .iter()
            .position(|e| *e == Entry::Cell(Cell::Pic(Pic::Knob(k))))
            .and_then(|i| self.cell_rect_in(g, &entries, i));
        outcome(cell.is_some_and(|cell| self.adjust_knob(k, on_wheel, cell, at, s)))
    }

    pub(super) fn activate_pic(&mut self, pic: Pic, s: &mut Settings) -> Outcome {
        let focus = self.focus;
        let changed = self.run_pic(pic, 1, s);
        // 键盘进出子页后焦点落在首个控件上。
        if matches!(pic, Pic::Open(_) | Pic::Back) {
            self.focus = focus.map(|mut f| {
                f.index = 0;
                f
            });
        }
        outcome(changed)
    }

    pub(super) fn step_pic(&mut self, pic: Pic, delta: isize, s: &mut Settings) -> Outcome {
        if is_button(pic) {
            return Outcome::None;
        }
        outcome(self.run_pic(pic, delta, s))
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_pic(
        &self,
        out: &mut DrawList,
        r: Rect,
        pic: Pic,
        hover: bool,
        focused: bool,
        s: &Settings,
        reduced: bool,
        g: &Geometry,
    ) {
        let locked = lock_key(&self.picture, pic, s).is_some();
        let title = tr(&format!("picture.name.{}", name(pic)));
        if is_button(pic) {
            let opts = ButtonOptions {
                variant: ButtonVariant::Secondary,
                state: ButtonState {
                    hover: hover && !locked,
                    focused,
                    enabled: !locked,
                    ..ButtonState::default()
                },
                reduced_motion: reduced,
                breakpoint: g.breakpoint,
                ..ButtonOptions::default()
            };
            draw_button(out, r, &title, &opts);
            return;
        }
        let tokens = out.look.tokens();
        let corners = if out.look == Look::Classic {
            Radius::R0.corners()
        } else {
            Radius::R2.corners()
        };
        let bg = if hover && !locked {
            tokens.surface_elevated
        } else {
            tokens.surface_recessed.with_alpha(150)
        };
        out.fill_rounded(r, corners, bg);
        out.frame_rounded(r, corners, tokens.border_subtle, 1.0);
        let r = match pic {
            Pic::Knob(k) => wheel(k, r).map_or(r, |w| {
                w.draw(out, &s.look.grade);
                w.inset(r)
            }),
            _ => r,
        };
        let name_color = if locked {
            tokens.text_disabled
        } else {
            tokens.text_primary
        };
        // 改过的项在名字后写出调整前的值，供对照。
        let title = match self.picture.before() {
            Some(old) if value_text(pic, old) != value_text(pic, s) => tr_args(
                "picture.was",
                &[("name", &title), ("value", &value_text(pic, old))],
            ),
            _ => title,
        };
        let segmented = if pic == Pic::Tabs {
            Some((picture_cinema::PAGES, self.picture.section))
        } else {
            choices(pic, s)
        };
        let (size, width) = match segmented {
            Some(_) => (FONT_CAPTION, r.w - 12.0),
            None => (FONT_BODY, r.w * 0.66),
        };
        out.styled_text(
            r.x + 6.0,
            r.y + 2.0,
            title,
            size,
            FontStyle::Regular,
            Some(width.max(20.0)),
            name_color,
            Align::Left,
        );
        if let Some((labels, sel)) = segmented {
            let labels: Vec<String> = labels.iter().map(|k| tr(k)).collect();
            let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
            let mut st = SegmentedState::new(sel);
            st.focused = focused;
            st.enabled = !locked;
            draw_segmented(out, Self::segmented_rect(r), &refs, &st, reduced);
        } else if let Pic::Knob(k) = pic {
            out.styled_text(
                r.right() - 6.0,
                r.y + 4.0,
                value_text(pic, s),
                FONT_BODY,
                FontStyle::MonoNumeric,
                Some((r.w * 0.32).max(20.0)),
                if locked {
                    tokens.text_disabled
                } else {
                    tokens.accent_primary.fg
                },
                Align::Right,
            );
            if let Some((lo, hi, _)) = range(k) {
                slider_with_ticks(
                    out,
                    Self::slider(r),
                    (knob_value(k, s) - lo) / (hi - lo),
                    "",
                    5,
                    hover,
                    focused,
                    !locked,
                    g.breakpoint,
                );
            }
        }
        if focused {
            draw_focus_ring(out, r);
        }
    }

    /// 两行说明：预期变化与性能影响；实际状态或不可用原因。
    pub(super) fn describe_pic(
        &self,
        pic: Pic,
        s: &Settings,
    ) -> (String, Option<EffectBadge>, bool) {
        let desc = tr(&format!("picture.desc.{}", name(pic)));
        let desc = picture_status::description(&self.picture, pic, s, desc);
        let lock = lock_key(&self.picture, pic, s);
        let status = match lock {
            Some(key) => tr(key),
            None => tr(note_key(pic, s).unwrap_or("picture.status.live")),
        };
        let warn = lock.is_some() && !matches!(pic, Pic::Apply | Pic::Undo);
        (format!("{desc}\n{status}"), None, warn)
    }
}

fn outcome(changed: bool) -> Outcome {
    if changed {
        Outcome::Changed
    } else {
        Outcome::None
    }
}
