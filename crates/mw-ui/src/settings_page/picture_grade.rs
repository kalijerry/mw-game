//! 七段调色台。角度配合强度表示色轮的极坐标，四路轮和八色分调分别记住上次选择。
use super::picture::{Group, Knob, Pic};
use super::tabs::Cell;
use crate::draw::{Color, DrawList, Rect};
use crate::i18n::tr;
use crate::settings::picture::GradePrefs;
use Control::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Control {
    Switch(usize),
    Basic(usize),
    Zone(usize, usize),
    Band,
    Hsl(usize),
    LevelChannel,
    Level(usize),
    Point(usize),
    Split(usize, usize),
    CdlChannel,
    Cdl(usize),
    Saturation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GradeKnob {
    pub(super) name: &'static str,
    control: Control,
}

const fn cell(control: Control, name: &'static str) -> Cell {
    Cell::Pic(Pic::Knob(Knob::Grade(GradeKnob { name, control })))
}

pub(super) const CELLS: &[Cell] = &[
    Cell::Pic(Pic::Back),
    Cell::Pic(Pic::Reset(Group::Grade)),
    Cell::Pic(Pic::Apply),
    Cell::Pic(Pic::Undo),
    cell(Switch(0), "grade_base"),
    cell(Basic(0), "grade_temp"),
    cell(Basic(1), "grade_tint"),
    cell(Basic(2), "grade_contrast"),
    cell(Basic(3), "grade_pivot"),
    cell(Basic(4), "grade_vib"),
    cell(Basic(5), "grade_roll"),
    cell(Basic(6), "grade_shadow"),
    cell(Switch(1), "grade_zones"),
    cell(Zone(0, 0), "grade_low_h"),
    cell(Zone(0, 1), "grade_low_s"),
    cell(Zone(1, 0), "grade_mid_h"),
    cell(Zone(1, 1), "grade_mid_s"),
    cell(Zone(2, 0), "grade_high_h"),
    cell(Zone(2, 1), "grade_high_s"),
    cell(Switch(2), "grade_hsl"),
    cell(Band, "grade_band"),
    cell(Hsl(0), "grade_rotate"),
    cell(Hsl(1), "grade_chroma"),
    cell(Hsl(2), "grade_light"),
    cell(Switch(3), "grade_levels"),
    cell(LevelChannel, "grade_channel"),
    cell(Level(0), "grade_lift"),
    cell(Level(1), "grade_gamma"),
    cell(Level(2), "grade_gain"),
    cell(Switch(4), "grade_curve"),
    cell(Point(0), "grade_p0"),
    cell(Point(1), "grade_p10"),
    cell(Point(2), "grade_p25"),
    cell(Point(3), "grade_p50"),
    cell(Point(4), "grade_p75"),
    cell(Point(5), "grade_p90"),
    cell(Point(6), "grade_p100"),
    cell(Switch(5), "grade_split"),
    cell(Split(0, 0), "grade_dark_h"),
    cell(Split(0, 1), "grade_dark_s"),
    cell(Split(1, 0), "grade_bright_h"),
    cell(Split(1, 1), "grade_bright_s"),
    cell(Switch(6), "grade_cdl"),
    cell(CdlChannel, "grade_rgb"),
    cell(Cdl(0), "grade_slope"),
    cell(Cdl(1), "grade_offset"),
    cell(Cdl(2), "grade_power"),
    cell(Saturation, "grade_sat"),
];

const RED: &str = "picture.grade.band.0";
const GREEN: &str = "picture.grade.band.3";
const BLUE: &str = "picture.grade.band.5";

impl GradeKnob {
    pub(super) const fn header(self) -> Option<&'static str> {
        if let Switch(i) = self.control {
            Some(
                [
                    "picture.group.grade_1",
                    "picture.group.grade_2",
                    "picture.group.grade_3",
                    "picture.group.grade_4",
                    "picture.group.grade_5",
                    "picture.group.grade_6",
                    "picture.group.grade_7",
                ][i],
            )
        } else {
            None
        }
    }

    pub(super) const fn range(self) -> Option<(f32, f32, f32)> {
        let (lo, hi) = match self.control {
            Switch(_) | LevelChannel | CdlChannel => return None,
            Basic(2) => (25., 200.),
            Basic(3) => (1., 100.),
            Basic(5) | Point(_) | Zone(_, 1) | Split(_, 1) => (0., 100.),
            Zone(_, _) | Split(_, _) => (0., 359.),
            Band => (0., 7.),
            Hsl(0) => (-180., 180.),
            Level(1 | 2) | Cdl(2) => (10., 200.),
            Cdl(0) | Saturation => (0., 200.),
            _ => (-100., 100.),
        };
        Some((lo, hi, 1.))
    }

    pub(super) fn choices(self, p: &GradePrefs) -> Option<(&'static [&'static str], usize)> {
        match self.control {
            Switch(i) => Some((
                &["picture.grade.off", "picture.grade.on"],
                usize::from(p.enabled[i]),
            )),
            LevelChannel => Some((
                &["picture.grade.master", RED, GREEN, BLUE],
                usize::from(p.level_channel.min(3)),
            )),
            CdlChannel => Some((&[RED, GREEN, BLUE], usize::from(p.cdl_channel.min(2)))),
            _ => None,
        }
    }

    pub(super) fn value(self, p: &GradePrefs) -> f32 {
        f32::from(match self.control {
            Basic(i) => p.basic[i],
            Zone(i, j) => p.zones[i][j],
            Band => i16::from(p.band.min(7)),
            Hsl(i) => p.hsl[usize::from(p.band.min(7))][i],
            Level(i) => p.levels[i][usize::from(p.level_channel.min(3))],
            Point(i) => p.curve[i],
            Split(i, j) => p.split[i][j],
            Cdl(i) => p.cdl[i][usize::from(p.cdl_channel.min(2))],
            Saturation => p.saturation,
            Switch(_) | LevelChannel | CdlChannel => 0,
        })
    }

    pub(super) fn set(self, p: &mut GradePrefs, v: i16) {
        match self.control {
            Switch(i) => p.enabled[i] = v != 0,
            Basic(i) => p.basic[i] = v,
            Zone(i, j) => p.zones[i][j] = v,
            Band => p.band = v.clamp(0, 7) as u8,
            Hsl(i) => p.hsl[usize::from(p.band.min(7))][i] = v,
            LevelChannel => p.level_channel = v.clamp(0, 3) as u8,
            Level(i) => p.levels[i][usize::from(p.level_channel.min(3))] = v,
            Point(i) => {
                let lo = if i == 0 { 0 } else { p.curve[i - 1] };
                let hi = p.curve.get(i + 1).copied().unwrap_or(100);
                p.curve[i] = v.max(lo).min(hi);
            }
            Split(i, j) => p.split[i][j] = v,
            CdlChannel => p.cdl_channel = v.clamp(0, 2) as u8,
            Cdl(i) => p.cdl[i][usize::from(p.cdl_channel.min(2))] = v,
            Saturation => p.saturation = v,
        }
    }

    pub(super) fn format(self, v: f32) -> String {
        match self.control {
            Band => tr(&format!("picture.grade.band.{v}")),
            Hsl(0) | Zone(_, 0) | Split(_, 0) => format!("{v}°"),
            _ => format!("{v}%"),
        }
    }
}

/// 同一块色轮既能拖动也能用右侧滑条精调。仅色相行和三只四路轮占用左侧空间。
pub(super) fn wheel(k: Knob, r: Rect) -> Option<Wheel> {
    let Knob::Grade(g) = k else { return None };
    matches!(g.control, Zone(_, 0) | Split(_, 0) | Level(_)).then_some(Wheel {
        center: [r.x + 21., r.y + r.h * 0.5],
        control: g.control,
    })
}

pub(super) struct Wheel {
    center: [f32; 2],
    control: Control,
}

impl Wheel {
    pub(super) fn inset(&self, r: Rect) -> Rect {
        Rect::new(r.x + 42., r.y, r.w - 42., r.h)
    }

    pub(super) fn set(&self, at: (f32, f32), p: &mut GradePrefs) -> bool {
        let (x, y) = (at.0 - self.center[0], at.1 - self.center[1]);
        let d = (x.hypot(y) / 15.).min(1.);
        let a = y.atan2(x);
        let input = [
            (a.to_degrees().round() as i16).rem_euclid(360),
            (100. * d).round() as i16,
        ];
        let old = *p;
        match self.control {
            Zone(i, _) => p.zones[i] = input,
            Split(i, _) => p.split[i] = input,
            Level(i) => {
                // 向相隔 120° 的三个通道投影，中心回到中性。总量留给右侧滑条。
                let (mid, scale) = level_scale(i);
                for (j, c) in p.levels[i][1..].iter_mut().enumerate() {
                    let angle = a - j as f32 * std::f32::consts::TAU / 3.;
                    *c = (mid + angle.cos() * scale * d).round() as i16;
                }
            }
            _ => return false,
        }
        *p != old
    }

    pub(super) fn draw(&self, out: &mut DrawList, p: &GradePrefs) {
        use std::f32::consts::TAU;
        let polar = |[h, s]: [i16; 2]| (f32::from(h).to_radians(), f32::from(s) / 100.);
        let (angle, d) = match self.control {
            Zone(i, _) => polar(p.zones[i]),
            Split(i, _) => polar(p.split[i]),
            Level(i) => {
                let [_, r, g, b] = p.levels[i].map(f32::from);
                let (x, y) = (r - (g + b) * 0.5, (g - b) * 0.8660254);
                (y.atan2(x), x.hypot(y) / (1.5 * level_scale(i).1))
            }
            _ => return,
        };
        let step = TAU / 18.;
        for j in 0..18 {
            let a = j as f32 * step;
            let [r, g, b] = [0., 4., 2.].map(|offset| {
                let amp = (((j as f32 / 3. + offset) % 6. - 3.).abs() - 1.).clamp(0., 1.);
                (48. + amp * 196.) as u8
            });
            out.sector(
                self.center,
                10.,
                17.,
                a - 0.5 * step,
                a + 0.5 * step,
                Color(r, g, b, 255),
            );
        }
        let t = d.min(1.) * 14.;
        let dot = [
            self.center[0] + angle.cos() * t,
            self.center[1] + angle.sin() * t,
        ];
        out.sector(dot, 0., 3., 0., TAU, Color(255, 255, 255, 255));
        out.arc(dot, 3., 0., TAU, Color(0, 0, 0, 255), 1.);
    }
}

fn level_scale(i: usize) -> (f32, f32) {
    if i == 0 {
        (0., 100.)
    } else {
        (100., 90.)
    }
}
