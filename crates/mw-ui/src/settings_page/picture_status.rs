//! 对照选择和实际画质。读取生效限制，不覆盖玩家保存的偏好。
use super::layout::label;
use super::picture::Knob;
use super::picture::{lite_limit, lock_key, note_key, Pic, PictureState};
use super::picture_cells::name;
use super::picture_ui::value_text;
use super::picture_values::choices;
use crate::i18n::{tr, tr_args};
use crate::settings::Field;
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

/// 设置项标题；画质有单项改动时在档位后标出「自定义」。
pub(super) fn field_title(f: Field, s: &Settings) -> String {
    if f == Field::Shaders && !s.custom_items().is_empty() {
        return tr_args("picture.custom_title", &[("name", &label(f))]);
    }
    label(f)
}

/// 重新选档前列出会被重置的项。
pub(super) fn reset_notice(s: &Settings) -> String {
    let items: Vec<String> = s
        .custom_items()
        .into_iter()
        .map(|i| tr(&format!("picture.name.{}", name(Pic::Item(i)))))
        .collect();
    tr_args(
        "picture.reset_notice",
        &[("items", &items.join(&tr("picture.list_sep")))],
    )
}
