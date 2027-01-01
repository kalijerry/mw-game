//! 影视天气云。拖动任一云形参数时，以正在显示的形态为起点进入自定义。
use super::picture::{Group, Knob, Pic};
use super::tabs::Cell;
use crate::i18n::tr;
use crate::settings::picture::{CloudPrefs, QualityItem};
use crate::settings::Settings;
use CloudKnob::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloudKnob {
    Style,
    Shape(usize),
    Range,
    Orders,
    Checker,
    Guard,
    Stained,
}

const fn row(k: CloudKnob) -> Cell {
    Cell::Pic(Pic::Knob(Knob::Clouds(k)))
}

pub(super) const CLOUDS_CELLS: &[Cell] = &[
    Cell::Pic(Pic::Back),
    Cell::Pic(Pic::Reset(Group::Clouds)),
    Cell::Pic(Pic::Apply),
    Cell::Pic(Pic::Undo),
    Cell::Pic(Pic::Item(QualityItem::CloudsFog)),
    row(Style),
    row(Shape(0)),
    row(Shape(1)),
    row(Shape(2)),
    row(Shape(3)),
    row(Orders),
    row(Range),
    row(Checker),
    row(Guard),
    row(Stained),
];

const STYLES: [&str; 8] = [
    "picture.clouds.full",
    "picture.clouds.scattered",
    "picture.clouds.layered",
    "picture.clouds.fair",
    "picture.clouds.soft",
    "picture.clouds.thunder",
    "picture.clouds.overcast",
    "picture.clouds.custom",
];

pub(super) const fn name(k: CloudKnob) -> &'static str {
    match k {
        Style => "cloud_style",
        Shape(i) => [
            "cloud_coverage",
            "cloud_flat",
            "cloud_height",
            "cloud_erosion",
        ][i],
        Range => "cloud_range",
        Orders => "cloud_orders",
        Checker => "cloud_checker",
        Guard => "cloud_guard",
        Stained => "cloud_stained",
    }
}

pub(super) const fn range(k: CloudKnob) -> Option<(f32, f32, f32)> {
    match k {
        Style => Some((0., CloudPrefs::CUSTOM as f32, 1.)),
        Shape(i) => {
            let (lo, hi) = CloudPrefs::BOUNDS[i];
            Some((lo, hi, 0.01))
        }
        Range => Some((20., 160., 5.)),
        _ => None,
    }
}

pub(super) fn knob_value(k: CloudKnob, s: &Settings) -> f32 {
    match k {
        Style => s.clouds.style as f32,
        Shape(i) => s.clouds.shape()[i],
        Range => f32::from(s.clouds.km),
        _ => 0.,
    }
}

pub(super) fn value_text(k: CloudKnob, s: &Settings) -> String {
    match k {
        Style => tr(STYLES[s.clouds.style.min(CloudPrefs::CUSTOM)]),
        Range => format!("{} km", s.clouds.km),
        _ => format!("{}%", (knob_value(k, s) * 100.).round()),
    }
}

pub(super) fn set_knob(k: CloudKnob, v: f32, s: &mut Settings) {
    let c = &mut s.clouds;
    match k {
        Style => c.style = v as usize,
        Shape(i) => {
            c.custom = c.shape();
            c.style = CloudPrefs::CUSTOM;
            c.custom[i] = v;
        }
        Range => c.km = v as u16,
        _ => {}
    }
}

const ORDERS: [&str; 5] = [
    "picture.clouds.one",
    "picture.clouds.two",
    "picture.clouds.three",
    "picture.clouds.four",
    "picture.clouds.eight",
];
const SWITCH: [&str; 2] = ["picture.clouds.off", "picture.clouds.on"];

pub(super) fn choices(k: CloudKnob, s: &Settings) -> Option<(&'static [&'static str], usize)> {
    let c = &s.clouds;
    match k {
        Orders => Some((
            &ORDERS,
            CloudPrefs::ORDERS
                .iter()
                .position(|x| *x == c.orders)
                .unwrap_or(4),
        )),
        Checker => Some((&SWITCH, usize::from(c.checkerboard))),
        Guard => Some((&SWITCH, usize::from(c.guard))),
        Stained => Some((&SWITCH, usize::from(c.stained))),
        _ => None,
    }
}

pub(super) fn choose(k: CloudKnob, n: usize, s: &mut Settings) {
    let c = &mut s.clouds;
    match k {
        Orders => c.orders = CloudPrefs::ORDERS[n.min(4)],
        Checker => c.checkerboard = n != 0,
        Guard => c.guard = n != 0,
        Stained => c.stained = n != 0,
        _ => {}
    }
}

pub(super) fn reset(s: &mut Settings) {
    s.clouds = CloudPrefs::default();
}
