//! 控制台版面的页面登记与翻译。给一类页面登记一条 [`Spec`] 就换成新版面。
//!
//! 装取按钮自动变成格子，登记的行变成多选一和量条，其余行进读数页；
//! 认不出的按钮照原样留在主页，不会丢。

mod control_room;

use super::{find_item, split_label_val};
use mw_items::{ItemId, ItemRegistry};
use mw_play::{SiteAction, SitePage, SiteValue};
use mw_ui::i18n::{item_def_name, tr};
use mw_ui::machine::Tone;
use mw_ui::site_screen::{Cell, ChoiceOption, ChoiceRow, ConsoleView, Meter};

/// 一组多选一：标题键、当前值在哪一行、各项的（按钮键、行值、文字键）。
pub(super) struct Choice {
    caption: &'static str,
    row: &'static str,
    options: &'static [(&'static str, &'static str, &'static str)],
}

/// “现有 / 需要”形式的行画成量条；`limit` 为真时第二个数是上限。
pub(super) struct Gauge {
    row: &'static str,
    label: &'static str,
    limit: bool,
}

/// 一类页面的版面登记。
pub(super) struct Spec {
    /// 状态行右侧写哪一行；`progress` 为真时它是“第几 / 共几”，同时画进度条。
    right: &'static str,
    progress: bool,
    choices: &'static [Choice],
    gauges: &'static [Gauge],
}

const fn gauge(row: &'static str, label: &'static str, limit: bool) -> Gauge {
    Gauge { row, label, limit }
}

const QUANTUM: Spec = Spec {
    right: "q_left",
    progress: false,
    choices: &[
        Choice {
            caption: "ui.site.console.next_task",
            row: "q_next",
            options: &[
                ("quantum_task:0", "q_ratio", "ui.site.value.q_ratio"),
                ("quantum_task:1", "q_route", "ui.site.value.q_route"),
                ("quantum_task:2", "q_schedule", "ui.site.value.q_schedule"),
                ("quantum_task:3", "q_topic", "ui.site.value.q_topic"),
            ],
        },
        Choice {
            caption: "ui.site.console.distance",
            row: "q_distance",
            options: &[
                ("quantum_distance:0", "3", "ui.site.console.d3"),
                ("quantum_distance:1", "5", "ui.site.console.d5"),
                ("quantum_distance:2", "7", "ui.site.console.d7"),
            ],
        },
    ],
    gauges: &[
        gauge("q_logical", "ui.site.console.logical", false),
        gauge("q_stage_count", "ui.site.console.stages", false),
        gauge("q_helium_count", "ui.site.console.helium", false),
        gauge("q_heat", "ui.site.console.heat", true),
    ],
};

const GRAVITY: Spec = Spec {
    right: "gravity_stage",
    progress: true,
    choices: &[Choice {
        caption: "ui.site.console.grade",
        row: "gravity_grade",
        options: &[
            ("gravity_grade:1", "1", "ui.site.console.grade1"),
            ("gravity_grade:2", "2", "ui.site.console.grade2"),
            ("gravity_grade:3", "3", "ui.site.console.grade3"),
        ],
    }],
    gauges: &[
        gauge("gravity_strength", "ui.site.console.strength", false),
        gauge("gravity_margin", "ui.site.console.margin", false),
        gauge("gravity_ring_life", "ui.site.console.ring", false),
    ],
};

/// 这类页面的登记；没登记的照旧版面。
pub(super) fn spec(kind: &str) -> Option<&'static Spec> {
    match kind {
        "quantum_cabinet" | "quantum_annealer" => Some(&QUANTUM),
        "gravity_press" => Some(&GRAVITY),
        "control_room" => Some(&control_room::SPEC),
        _ => None,
    }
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
        if put.is_some() {
            cell.put = Some(i);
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
    let spec = spec(&page.kind).expect("只有登记过的页面走控制台版面");
    let mut used = vec![spec.right];
    let status = rows
        .first()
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
        let Some(current) = raw(page, c.row) else {
            continue;
        };
        used.push(c.row);
        let options = c
            .options
            .iter()
            .map(|&(key, value, label)| ChoiceOption {
                label: tr(label),
                selected: value == current,
                action: actions.iter().position(|a| a.key == key),
            })
            .collect();
        choices.push(ChoiceRow {
            caption: tr(c.caption),
            options,
        });
    }
    let (loops, overflow) = control_room::loops(page);
    if !loops.is_empty() {
        used.push("cr_loop");
        choices.extend(loops);
    }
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
            label: tr(g.label),
            value: value.to_owned(),
            ratio: ratio(numbers),
            tone: if good { Tone::Running } else { Tone::Blocked },
        });
    }
    let cells = cells(actions, items, held);
    let in_cells = |i: usize| cells.iter().any(|c| c.put == Some(i) || c.take == Some(i));
    let grouped = |i: usize| {
        let key = &actions[i].key;
        in_cells(i)
            || spec
                .choices
                .iter()
                .any(|c| c.options.iter().any(|o| o.0 == key))
    };
    let mut readouts: Vec<_> = page
        .rows
        .iter()
        .zip(rows)
        .skip(1)
        .filter(|((key, _), _)| !used.iter().any(|u| u == key))
        .map(|(_, row)| split_label_val(row))
        .collect();
    readouts.extend(overflow);
    ConsoleView {
        tabs: [
            tr("ui.site.console.tab_main"),
            tr("ui.site.console.tab_info"),
        ],
        status: (status, right),
        tone: tones.first().copied().unwrap_or_default(),
        progress,
        choices,
        meters,
        extras: (0..actions.len()).filter(|&i| !grouped(i)).collect(),
        cells,
        readouts,
    }
}

#[cfg(test)]
mod tests;
