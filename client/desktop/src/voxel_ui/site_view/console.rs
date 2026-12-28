//! 控制台版面的页面登记与翻译。给一类页面登记一条 [`Spec`] 就换成新版面。
//!
//! 装取按钮自动变成格子，登记的行变成多选一和量条，其余行进读数页；
//! 认不出的按钮照原样留在主页，不会丢。

mod control_room;
mod custom;
mod field;
mod hall;
mod rail;
mod specs;
mod steps;

use super::{find_item, split_label_val};
use mw_items::{ItemId, ItemRegistry};
use mw_play::{SiteAction, SitePage, SiteValue};
use mw_ui::i18n::{item_def_name, tr};
use mw_ui::machine::Tone;
use mw_ui::site_screen::{Cell, ChoiceOption, ChoiceRow, ConsoleView, Meter};
pub(super) use specs::spec;

/// 存入按钮多到排不下的页面，没登记版面也换成控制台版面，按钮收成格子。
pub(super) fn crowded(actions: &[SiteAction]) -> bool {
    let puts = actions.iter().filter_map(|a| mw_play::parse_put(&a.key));
    puts.map(|p| p.0)
        .collect::<std::collections::BTreeSet<_>>()
        .len()
        >= 6
}

fn raw<'a>(page: &'a SitePage, key: &str) -> Option<&'a str> {
    let value = &page.rows.iter().find(|r| r.0 == key)?.1;
    match value {
        SiteValue::Text(s) | SiteValue::Item(s) | SiteValue::Fluid(s) => Some(s),
        SiteValue::Key(k) => Some(k),
    }
}

/// `"a / b"` 两个数。
fn pair(text: &str) -> Option<(f32, f32)> {
    let (a, b) = text.split_once('/')?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

fn ratio((have, total): (f32, f32)) -> f32 {
    if total <= 0.0 {
        1.0
    } else {
        (have / total).clamp(0.0, 1.0)
    }
}

fn icon_of(items: &ItemRegistry, key: &str) -> Option<(ItemId, [u8; 3])> {
    let (id, color) = find_item(items, key);
    Some((id?, color))
}

fn metered(page: &SitePage, key: &str) -> bool {
    (key.starts_with("contract_need:") || key == "contract_crates")
        && raw(page, key).is_some_and(|v| v.contains('/'))
}

/// 装取按钮按物品归成格子：取回、取出按钮的件数就是设备里现有的。
fn cells(actions: &[SiteAction], items: &ItemRegistry, held: &dyn Fn(ItemId) -> u32) -> Vec<Cell> {
    let mut out: Vec<(String, Cell)> = Vec::new();
    for (i, a) in actions.iter().enumerate() {
        let put = mw_play::parse_put(&a.key);
        let draw = mw_play::parse_draw(&a.key);
        let take = draw.or_else(|| mw_play::parse_take(&a.key));
        let Some((key, n)) = put.or(take) else {
            continue;
        };
        let at = out.iter().position(|c| c.0 == key).unwrap_or_else(|| {
            let (item, color) = find_item(items, key);
            let name = item.map_or_else(|| key.to_owned(), |id| item_def_name(items.get(id)));
            let cell = Cell {
                item,
                color,
                name,
                count: 0,
                have: item.map_or(0, held),
                put: None,
                take: None,
                take_label: String::new(),
            };
            out.push((key.to_owned(), cell));
            out.len() - 1
        });
        let cell = &mut out[at].1;
        if put.is_some() && cell.put.is_none() {
            cell.put = Some(i);
        } else if put.is_some() {
            // 同一样东西的第二个存入按钮（件数更多）放在格子下面。
            if cell.take.is_none() {
                cell.take = Some(i);
                cell.take_label = format!("×{n}");
            }
        } else {
            // 同一样东西既能取回又能取出时，后一个按钮照原样列在下面。
            if cell.take.is_none() {
                cell.take = Some(i);
                cell.count = n;
                let verb = if draw.is_some() { "draw" } else { "take" };
                cell.take_label = tr(&format!("ui.site.console.{verb}"));
            }
        }
    }
    out.into_iter().map(|c| c.1).collect()
}

/// 翻成控制台视图。`held` 查背包里某种物品有几件。
pub(super) fn build(
    page: &SitePage,
    rows: &[String],
    tones: &[Tone],
    actions: &[SiteAction],
    items: &ItemRegistry,
    held: &dyn Fn(ItemId) -> u32,
) -> ConsoleView {
    // 种植装置装上一种以后只剩一个按钮，固定登记，版面不跟着变。
    let plain =
        spec(&page.kind).is_none() || matches!(page.kind.as_str(), "dense_press" | "planter");
    let spec = spec(&page.kind).unwrap_or(&specs::PLAIN);
    let mut used = vec![spec.right];
    let status = rows
        .first()
        .filter(|_| spec.state)
        .map(|r| split_label_val(r).1)
        .unwrap_or_default();
    // 右侧写整行（带“还要”“压缩段”这类名字）。
    let right = page
        .rows
        .iter()
        .position(|r| r.0 == spec.right)
        .and_then(|i| rows.get(i).cloned())
        .unwrap_or_default();
    let progress = spec
        .progress
        .then(|| raw(page, spec.right).and_then(pair).map(ratio))
        .flatten();
    let mut choices = Vec::new();
    for c in spec.choices {
        // 不带行名的是一排直接做事的按钮，没有“当前项”。
        let current = if c.row.is_empty() {
            None
        } else {
            let Some(current) = raw(page, c.row) else {
                continue;
            };
            used.push(c.row);
            Some(current)
        };
        let options = c
            .options
            .iter()
            .map(|&(key, value, label)| ChoiceOption {
                label: tr(label),
                selected: current == Some(value),
                action: actions.iter().position(|a| a.key == key),
                item: specs::icon(key).and_then(|k| icon_of(items, k)),
            })
            .collect();
        choices.push(ChoiceRow {
            caption: tr(c.caption),
            options,
        });
    }
    for stepper in spec.steppers {
        if let Some(row) = steps::row(page, actions, stepper) {
            used.push(stepper.row);
            choices.push(row);
        }
    }
    let custom = custom::rows(page, rows, actions, items, held);
    used.extend(custom.used);
    choices.extend(custom.choices);
    let mut meters = Vec::new();
    for g in spec.gauges {
        let Some((value, numbers)) = raw(page, g.row).and_then(|v| Some((v, pair(v)?))) else {
            continue;
        };
        used.push(g.row);
        let (have, total) = numbers;
        let good = if g.limit {
            have <= total
        } else {
            have >= total
        };
        // 余量类的行本来就该往下掉，不按“不够”标红。
        let good = good || g.row == "gravity_margin" || g.row == "gravity_ring_life";
        meters.push(Meter {
            item: None,
            label: tr(g.label),
            value: value.to_owned(),
            ratio: ratio(numbers),
            tone: if good { Tone::Running } else { Tone::Blocked },
        });
    }
    let mut cells = cells(actions, items, held);
    for s in spec.stored {
        for (id, count, keys) in s.read(page) {
            used.extend(keys);
            let (item, color) = find_item(items, id);
            match cells.iter_mut().find(|c| item.is_some() && c.item == item) {
                Some(cell) => cell.count = count,
                // 背包里没有、也就没有放入按钮时，台上有的照样画出来。
                None if item.is_some() && count > 0 => cells.push(Cell {
                    item,
                    color,
                    name: item.map_or_else(|| id.to_owned(), |id| item_def_name(items.get(id))),
                    count,
                    have: 0,
                    put: None,
                    take: None,
                    take_label: String::new(),
                }),
                None => {}
            }
        }
    }
    cells.extend(custom.cells);
    meters.extend(custom.meters);
    let in_cells = |i: usize| cells.iter().any(|c| c.put == Some(i) || c.take == Some(i));
    let grouped = |i: usize| {
        in_cells(i)
            || spec
                .steppers
                .iter()
                .any(|s| steps::owns(s, &actions[i].key))
            || choices
                .iter()
                .any(|c| c.options.iter().any(|o| o.action == Some(i)))
    };
    // 这几行放在主页状态下面，不进读数页；没登记版面的页面前几行都放主页。
    let rows_after_status = page.rows.iter().skip(usize::from(spec.state));
    let first: Vec<&str> = rows_after_status.take(5).map(|r| &*r.0).collect();
    let noted = |key: &str| {
        (plain && first.contains(&key))
            || key.starts_with("warp_next_")
            || matches!(key, "warp_from" | "endgame_gap" | "endgame_excess")
            || (key.starts_with("contract_")
                && !matches!(
                    key,
                    "contract_state" | "contract_benches" | "contract_crates"
                )
                && !key.starts_with("contract_need:"))
    };
    let mut notes: Vec<_> = page
        .rows
        .iter()
        .zip(rows)
        .filter(|((key, _), _)| noted(key))
        .map(|(_, row)| split_label_val(row))
        .collect();
    notes.extend(custom.notes);
    let mut readouts: Vec<_> = page
        .rows
        .iter()
        .zip(rows)
        .skip(usize::from(spec.state))
        .filter(|((key, _), _)| {
            !noted(key)
                // 画成量条的分项和箱数不再重复列出。
                && !metered(page, key)
                // `前缀_` 结尾的项按前缀算用过。
                && !used.iter().any(|u| u == key || (u.ends_with('_') && key.starts_with(*u)))
        })
        .map(|(_, row)| split_label_val(row))
        .collect();
    readouts.extend(custom.readouts);
    let extras = (0..actions.len()).filter(|&i| !grouped(i)).collect();
    ConsoleView {
        tabs: [
            tr("ui.site.console.tab_main"),
            tr("ui.site.console.tab_info"),
        ],
        status: (status, right),
        tone: tones.first().copied().unwrap_or_default(),
        progress,
        notes,
        choices,
        meters,
        extras,
        cells,
        readouts,
    }
}

#[cfg(test)]
mod tests;
