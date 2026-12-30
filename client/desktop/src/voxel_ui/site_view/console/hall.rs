//! 厂房说明页：缺什么和进出的料放在主页，其余数字进读数页。
//!
//! 版面不能滚动，主页的提示行和格子都有上限，放不下的照原样列在读数页。

use super::custom::Custom;
use super::{find_item, pair, ratio, split_label_val};
use mw_items::{ItemId, ItemRegistry};
use mw_play::{SitePage, SiteValue};
use mw_ui::i18n::{item_def_name, tr_args};
use mw_ui::machine::Tone;
use mw_ui::site_screen::{Cell, Meter};

const NOTES: usize = 6;
const METERS: usize = 3;
const CELLS: usize = 10;

/// 状态行和右侧那一行由登记表画，这里不再动。
const SHOWN: [&str; 2] = ["plant_state", "part_state"];

fn note(out: &mut Custom, text: &str) {
    let line = split_label_val(text);
    if out.notes.len() < NOTES {
        out.notes.push(line);
    } else {
        out.readouts.push(line);
    }
}

/// 一格料；`prefix` 是进、出这类前缀的语言键。
fn good(
    out: &mut Custom,
    id: &str,
    prefix: Option<&str>,
    count: u32,
    items: &ItemRegistry,
    held: &dyn Fn(ItemId) -> u32,
) -> bool {
    let (item, color) = find_item(items, id);
    let Some(id) = item.filter(|_| out.cells.len() < CELLS) else {
        return false;
    };
    let name = item_def_name(items.get(id));
    out.cells.push(Cell {
        item,
        color,
        name: match prefix {
            Some(key) => tr_args(key, &[("item", &name)]),
            None => name,
        },
        count,
        have: held(id),
        put: None,
        take: None,
        take_label: String::new(),
    });
    true
}

/// 这几类页面的行都在这里分好了去处，通用的读数页不用再收一遍。
fn all_used() -> Custom {
    Custom {
        used: vec!["plant_", "piece_", "part_"],
        ..Custom::default()
    }
}

/// 厂房终端：洁净度和缺的辅助能力画量条，缺料画格子，停工、废品和瓶颈写提示。
pub(super) fn plant(
    page: &SitePage,
    text: &[String],
    items: &ItemRegistry,
    held: &dyn Fn(ItemId) -> u32,
) -> Custom {
    let mut out = all_used();
    for ((key, value), line) in page.rows.iter().zip(text) {
        let key = &**key;
        if SHOWN.contains(&key) || key == "plant_devices" {
            continue;
        }
        match value {
            SiteValue::Item(id) | SiteValue::Fluid(id)
                if ["plant_short", "plant_blocked", "plant_waiting"].contains(&key) =>
            {
                let prefix = format!("ui.site.console.{key}");
                if !good(&mut out, id, Some(&prefix), 0, items, held) {
                    out.readouts.push(split_label_val(line));
                }
            }
            SiteValue::Text(v) if v.contains('/') => {
                let numbers = pair(&v.replace('%', ""));
                let (label, value) = split_label_val(line);
                match numbers.filter(|_| out.meters.len() < METERS) {
                    Some(n) => out.meters.push(Meter {
                        item: None,
                        label,
                        value,
                        ratio: ratio(n),
                        tone: if n.0 >= n.1 {
                            Tone::Running
                        } else {
                            Tone::Blocked
                        },
                    }),
                    None => out.readouts.push((label, value)),
                }
            }
            // 坐标和用电量在读数页；主页留给自检结果和修复提示。
            _ if matches!(key, "plant_gap" | "plant_open_door" | "plant_demand") => {
                out.readouts.push(split_label_val(line));
            }
            _ => note(&mut out, line),
        }
    }
    out
}

/// 设备组件：进出的料和整组的工序段画格子，缺什么写提示，台数进读数页。
pub(super) fn piece(
    page: &SitePage,
    text: &[String],
    items: &ItemRegistry,
    held: &dyn Fn(ItemId) -> u32,
) -> Custom {
    let mut out = all_used();
    let mut rows = page.rows.iter().zip(text).peekable();
    while let Some(((key, value), line)) = rows.next() {
        let key = &**key;
        if SHOWN.contains(&key) || key == "piece_stations" {
            continue;
        }
        let prefix = match key {
            "piece_input" => Some("ui.site.console.piece_input"),
            "piece_output" => Some("ui.site.console.piece_output"),
            _ => None,
        };
        match value {
            // 料和工序段后面紧跟着它的件数、台数。
            SiteValue::Item(id) | SiteValue::Fluid(id)
                if prefix.is_some() || key == "piece_stage" =>
            {
                let number = rows.next_if(|((k, _), _)| k == "piece_held" || k == "piece_count");
                let held_text = match number {
                    Some(((_, SiteValue::Text(n)), _)) => n.as_str(),
                    _ => "0",
                };
                if let Some((have, need)) = pair(held_text) {
                    // 要用的料一行一样：图标、名字、现存 / 要，不够的标红。
                    let (name, color) = find_item(items, id);
                    out.meters.push(Meter {
                        item: name.map(|i| (i, color)),
                        label: split_label_val(line).1,
                        value: held_text.to_owned(),
                        ratio: ratio((have, need)),
                        tone: if have >= need {
                            Tone::Running
                        } else {
                            Tone::Blocked
                        },
                    });
                    continue;
                }
                let count = held_text.parse().unwrap_or(0);
                if !good(&mut out, id, prefix, count, items, held) {
                    let line = split_label_val(line);
                    out.readouts.push((line.0, format!("{} ×{count}", line.1)));
                }
            }
            SiteValue::Text(_) => out.readouts.push(split_label_val(line)),
            _ => note(&mut out, line),
        }
    }
    out
}

/// 发电部件：读数本来就少，都留在主页。
pub(super) fn part(page: &SitePage, text: &[String]) -> Custom {
    let mut out = all_used();
    for ((key, _), line) in page.rows.iter().zip(text) {
        if !SHOWN.contains(&&**key) && key != "part_output" {
            note(&mut out, line);
        }
    }
    out
}
