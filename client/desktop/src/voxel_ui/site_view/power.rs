//! 能源与核电控制台的 `SitePage` → `PowerView` 映射。

use super::super::site_station::bottleneck_pos;
use super::{parse_pair_ratio, split_label_val};
use mw_play::{SiteAction, SitePage, SiteValue};
use mw_ui::i18n::tr;
use mw_ui::machine::Tone;
use mw_ui::site_screen::{PowerUnitView, PowerView};

pub(super) fn build(
    page: &SitePage,
    rows: &[String],
    tones: &[Tone],
    actions: &[SiteAction],
) -> PowerView {
    let output_label = {
        let raw = tr("ui.site.row.station_power");
        let (head, _) = split_label_val(&raw);
        if head.contains("{v}") {
            head.replace("{v}", "").trim().to_owned()
        } else {
            head
        }
    };
    let mut output_value = "0 W".to_owned();
    let mut has_output = false;
    let mut running = 0usize;
    let mut total = 0usize;
    let mut faults = 0usize;
    let mut units = Vec::new();
    let mut notes = Vec::new();

    for (i, ((key, val), text)) in page.rows.iter().zip(rows).enumerate() {
        let tone = tones.get(i).copied().unwrap_or(Tone::Quiet);
        if key == "station_power" {
            if let SiteValue::Text(t) = val {
                output_value = format!("{t} W");
                has_output = t.trim().parse::<f64>().is_ok_and(|n| n > 0.0);
            }
            continue;
        }
        if let (Some([x, y, z]), SiteValue::Key(reason)) = (bottleneck_pos(key), val) {
            units.push(PowerUnitView {
                label: format!("{x}, {y}, {z}"),
                status: String::new(),
                tone: Tone::Blocked,
                detail: Some(tr(reason)),
                action_idx: actions.iter().position(|action| &action.key == key),
                danger_action: false,
            });
            continue;
        }
        if key == "station_bottlenecks_hidden" {
            units.push(PowerUnitView {
                label: tr("power.bottleneck.more"),
                status: match val {
                    SiteValue::Text(count) => count.clone(),
                    _ => String::new(),
                },
                tone: Tone::Quiet,
                detail: None,
                action_idx: None,
                danger_action: false,
            });
            continue;
        }
        if key.starts_with("station_idle.") {
            faults += 1;
            let (lbl, detail) = split_label_val(text);
            units.push(PowerUnitView {
                label: lbl,
                status: tr("ui.site.value.stalled"),
                tone: if tone == Tone::Quiet {
                    Tone::Waiting
                } else {
                    tone
                },
                detail: (!detail.is_empty()).then_some(detail),
                action_idx: None,
                danger_action: false,
            });
            continue;
        }
        if key.starts_with("station.") {
            if let SiteValue::Text(t) = val {
                if let Some((_, r, tot)) = parse_pair_ratio(t) {
                    running += r;
                    total += tot;
                    let (lbl, _) = split_label_val(text);
                    units.push(PowerUnitView {
                        label: lbl,
                        status: t.clone(),
                        tone: if r == 0 && tot > 0 {
                            Tone::Blocked
                        } else if r < tot {
                            Tone::Waiting
                        } else {
                            Tone::Running
                        },
                        detail: None,
                        action_idx: None,
                        danger_action: false,
                    });
                    continue;
                }
            }
        }
        if key == "station_where" || key == "station_one_at" {
            notes.push((text.clone(), tone));
            continue;
        }
        let (lbl, dv) = split_label_val(text);
        if tone == Tone::Blocked {
            faults += 1;
        } else if tone == Tone::Running {
            running += 1;
            total += 1;
        }
        units.push(PowerUnitView {
            label: lbl,
            status: if dv.is_empty() { "-".into() } else { dv },
            tone,
            detail: None,
            action_idx: None,
            danger_action: false,
        });
    }

    let mut scram_all_idx = None;
    let mut scram_indices = Vec::new();
    for (idx, act) in actions.iter().enumerate() {
        if act.key == mw_play::SCRAM_ALL {
            scram_all_idx = Some(idx);
        } else if let Some((n, _, want)) =
            mw_play::parse_station_valve(&act.key).or_else(|| mw_play::parse_station_core(&act.key))
        {
            if want == 0 {
                scram_indices.push(idx);
            } else {
                units.push(PowerUnitView {
                    label: format!("#{n}"),
                    status: "OFF".into(),
                    tone: Tone::Waiting,
                    detail: None,
                    action_idx: Some(idx),
                    danger_action: false,
                });
            }
        }
    }

    let load_ratio = if total > 0 {
        running as f32 / total as f32
    } else if has_output {
        1.0
    } else {
        0.0
    };
    PowerView {
        output_label,
        output_value,
        load_ratio,
        running_units: running,
        total_units: total.max(running),
        fault_units: faults,
        units,
        scram_all_idx,
        scram_indices,
        notes,
    }
}
