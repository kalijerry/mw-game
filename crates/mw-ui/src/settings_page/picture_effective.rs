//! 对照选择和实际画质。读取生效限制，不覆盖玩家保存的偏好。
use super::picture::Knob;
use super::picture::{lite_limit, lock_key, note_key, Pic, PictureState};
use super::picture_values::choices;
use super::picture_values::knob_value;
use crate::i18n::{tr, tr_args};
use crate::settings::Settings;

pub(super) fn description(state: &PictureState, pic: Pic, s: &Settings, desc: String) -> String {
    if !matches!(pic, Pic::Item(_) | Pic::Knob(_)) {
        return desc;
    }
    let selected = value_text(pic, s);
    if selected.is_empty() {
        return desc;
    }
    let effective = if let Some(reason) = lock_key(state, pic, s) {
        if reason == "picture.lock.comfort" {
            tr("picture.photo.off")
        } else {
            tr("picture.photo.unavailable")
        }
    } else if note_key(pic, s) == Some("picture.status.grade_linear") {
        tr("picture.photo.unavailable")
    } else if matches!(pic, Pic::Knob(Knob::Glow)) && !s.glow {
        tr("picture.photo.off")
    } else if let Pic::Item(i) = pic {
        if note_key(pic, s) == Some("picture.status.lite_cap") {
            let mut actual = s.clone();
            actual.set_quality(i, lite_limit(i));
            choices(pic, &actual).map_or_else(|| selected.clone(), |(labels, n)| tr(labels[n]))
        } else {
            selected.clone()
        }
    } else {
        selected.clone()
    };
    tr_args(
        "picture.photo.values",
        &[
            ("selected", &selected),
            ("effective", &effective),
            ("desc", &desc),
        ],
    )
}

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
        Knob::Focus => tr_args("picture.val.blocks", &[("count", &v.to_string())]),
        Knob::Camera(c) => super::picture_camera::value_text(c, s),
        Knob::Clouds(l) => super::picture_clouds::value_text(l, s),
        Knob::Grade(g) => g.format(v),
        Knob::Look(l) => super::picture_look::value_text(l, s),
        Knob::Materials(l) => super::picture_materials::value_text(l, s),
        Knob::Tape(t) => super::picture_analog::value_text(t, s),
        Knob::OpticsLens(o) => super::picture_optics::value_text(o, s),
        Knob::Sky(k) => k.text(v),
        _ => format!("{}%", (v * 100.0).round()),
    }
}
