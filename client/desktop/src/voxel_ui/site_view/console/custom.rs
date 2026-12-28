//! 登记表写不下的版面行：按页面内容现拼的几排指示或按钮。

use super::{control_room, field, hall};
use mw_items::{ItemId, ItemRegistry};
use mw_play::{SiteAction, SitePage, SiteValue};
use mw_ui::i18n::{item_def_name, tr, tr_args};
use mw_ui::machine::Tone;
use mw_ui::site_screen::{Cell, ChoiceOption, ChoiceRow, Meter};

/// 做菜、备料按钮一排几个。
const PER_ROW: usize = 3;

/// 主页上追加的行、挪到读数页的键值行、以及已经画掉的页面行键。
#[derive(Default)]
pub(super) struct Custom {
    pub(super) choices: Vec<ChoiceRow>,
    pub(super) readouts: Vec<(String, String)>,
    pub(super) used: Vec<&'static str>,
    pub(super) meters: Vec<Meter>,
    pub(super) cells: Vec<Cell>,
    /// 主页状态下面的提示行。
    pub(super) notes: Vec<(String, String)>,
}

pub(super) fn rows(
    page: &SitePage,
    text: &[String],
    actions: &[SiteAction],
    items: &ItemRegistry,
    held: &dyn Fn(ItemId) -> u32,
) -> Custom {
    match &*page.kind {
        "plant" => hall::plant(page, text, items, held),
        "piece" => hall::piece(page, text, items, held),
        "part" => hall::part(page, text),
        "bay" => field::bay(page, actions, items, held),
        "exp_depot" | "exp_pump" => field::orders(page, items),
        "control_room" => {
            let (choices, readouts) = control_room::loops(page);
            let used = if choices.is_empty() {
                Vec::new()
            } else {
                vec!["cr_loop"]
            };
            Custom {
                choices,
                readouts,
                used,
                ..Custom::default()
            }
        }
        "contract" | "contract_site" => Custom {
            meters: deliveries(page, items),
            ..Custom::default()
        },
        "garden" => Custom {
            choices: beds(page, items),
            ..Custom::default()
        },
        "kitchen" => Custom {
            choices: kitchen(actions, items),
            ..Custom::default()
        },
        _ => Custom::default(),
    }
}

/// “交到 / 要交”的行：按物品的分项和工地的成套箱各画一条量条。
fn deliveries(page: &SitePage, items: &ItemRegistry) -> Vec<Meter> {
    page.rows
        .iter()
        .filter_map(|(key, value)| {
            let SiteValue::Text(text) = value else {
                return None;
            };
            let label = match key.strip_prefix("contract_need:") {
                Some(id) => name(items, id),
                None if key == "contract_crates" => tr("ui.site.console.crates"),
                None => return None,
            };
            let (have, rest) = text.split_once('/')?;
            // 后面可能跟着“(+在检件数)”。
            let need = rest.split_whitespace().next()?;
            let (have, need): (f32, f32) = (have.trim().parse().ok()?, need.parse().ok()?);
            Some(Meter {
                item: None,
                label,
                value: text.clone(),
                ratio: (have / need.max(1.0)).clamp(0.0, 1.0),
                tone: if have >= need {
                    Tone::Running
                } else {
                    Tone::Blocked
                },
            })
        })
        .collect()
}

fn name(items: &ItemRegistry, id: &str) -> String {
    let found = items.id(id).map(|i| item_def_name(items.get(i)));
    found.unwrap_or_else(|| id.to_owned())
}

/// 四格苗床一排：每格写状态和剩余秒数，当前格高亮。
fn beds(page: &SitePage, items: &ItemRegistry) -> Vec<ChoiceRow> {
    let selected = page.rows.iter().find_map(|(k, v)| match v {
        SiteValue::Text(s) if k == "garden_selected" => s.parse::<usize>().ok(),
        _ => None,
    });
    let mut beds: Vec<(&str, String, Option<String>)> = Vec::new();
    for (key, value) in &page.rows {
        match value {
            SiteValue::Text(s) if key.starts_with("garden_") && key != "garden_selected" => {
                let seconds = s.split_once('/').map_or("", |p| p.1.trim());
                beds.push((key, seconds.to_owned(), None));
            }
            SiteValue::Item(id) if key == "garden_seed" => {
                if let Some(bed) = beds.last_mut() {
                    bed.2 = Some(name(items, id));
                }
            }
            _ => {}
        }
    }
    let Some(selected) = selected.filter(|_| !beds.is_empty()) else {
        return Vec::new();
    };
    let seed = beds.get(selected - 1).and_then(|b| b.2.clone());
    let seed = seed.unwrap_or_else(|| tr("ui.site.console.bed_empty"));
    let options = beds
        .iter()
        .enumerate()
        .map(|(i, (key, seconds, seed))| {
            let text = match seed {
                None => tr("ui.site.console.bed_empty"),
                Some(_) if seconds == "0" => tr("ui.site.console.bed_ripe"),
                Some(_) => tr_args("ui.site.console.bed_left", &[("s", seconds)]),
            };
            // 染蚀、隔板写在前面一个字。
            let mark = match *key {
                "garden_sick" => tr("ui.site.console.bed_sick"),
                "garden_isolated" => tr("ui.site.console.bed_isolated"),
                "garden_safe" => tr("ui.site.console.bed_walled"),
                _ => String::new(),
            };
            ChoiceOption {
                label: format!("{} {mark}{text}", i + 1),
                selected: i + 1 == selected,
                action: None,
                item: None,
            }
        })
        .collect();
    let n = selected.to_string();
    vec![ChoiceRow {
        caption: tr_args("ui.site.console.bed", &[("n", &n), ("seed", &seed)]),
        options,
    }]
}

/// 换菜单一排，做菜、备料各按成品名排成几排。
fn kitchen(actions: &[SiteAction], items: &ItemRegistry) -> Vec<ChoiceRow> {
    let find = |prefix: &str| -> Vec<ChoiceOption> {
        actions
            .iter()
            .enumerate()
            .filter_map(|(i, a)| {
                let made = a.key.strip_prefix(prefix)?;
                Some(ChoiceOption {
                    label: name(items, made),
                    selected: false,
                    action: Some(i),
                    item: None,
                })
            })
            .collect()
    };
    let turn: Vec<_> = ["kitchen_back", "kitchen_kind"]
        .into_iter()
        .filter_map(|key| {
            Some(ChoiceOption {
                label: tr(&format!("ui.site.act.{key}")),
                selected: false,
                action: Some(actions.iter().position(|a| a.key == key)?),
                item: None,
            })
        })
        .collect();
    let mut rows = Vec::new();
    for (caption, options) in [
        ("ui.site.console.menu", turn),
        ("ui.site.console.cook", find("cook:")),
        ("ui.site.console.prep", find("prep:")),
    ] {
        for (i, chunk) in options.chunks(PER_ROW).enumerate() {
            rows.push(ChoiceRow {
                caption: if i == 0 { tr(caption) } else { String::new() },
                options: chunk.to_vec(),
            });
        }
    }
    rows
}
