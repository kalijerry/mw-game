//! 立体仓库与废城工程点：货架格子和缺口量条。

use super::custom::Custom;
use super::{find_item, pair, ratio};
use mw_items::{ItemId, ItemRegistry};
use mw_play::{SiteAction, SitePage, SiteValue};
use mw_ui::i18n::{item_def_name, tr};
use mw_ui::machine::Tone;
use mw_ui::site_screen::{Cell, Meter};

/// 主页最多几条量条。
const METERS: usize = 3;

fn name(items: &ItemRegistry, id: &str) -> String {
    let found = items.id(id).map(|i| item_def_name(items.get(i)));
    found.unwrap_or_else(|| id.to_owned())
}

/// 仓库：存着的货一格一种，格子下的按钮发这一种；进出中的货进读数页。
pub(super) fn bay(
    page: &SitePage,
    actions: &[SiteAction],
    items: &ItemRegistry,
    held: &dyn Fn(ItemId) -> u32,
) -> Custom {
    let mut out = Custom {
        used: vec!["bay_stored", "bay_count", "bay_inbound", "bay_outbound"],
        ..Custom::default()
    };
    out.notes.push((
        tr("ui.site.console.bay_put"),
        tr("ui.site.console.bay_put_how"),
    ));
    let mut rows = page.rows.iter().peekable();
    while let Some((key, value)) = rows.next() {
        let SiteValue::Item(id) = value else {
            continue;
        };
        if !["bay_stored", "bay_inbound", "bay_outbound"].contains(&&**key) {
            continue;
        }
        // 件数紧跟在货种后面一行。
        let count = match rows.peek() {
            Some((k, SiteValue::Text(n))) if k == "bay_count" => n.parse().unwrap_or(0),
            _ => 0,
        };
        if key != "bay_stored" {
            let label = tr(&format!("ui.site.console.{key}"));
            out.readouts
                .push((label, format!("{} ×{count}", name(items, id))));
            continue;
        }
        let (item, color) = find_item(items, id);
        let ship = format!("bay:{id}");
        out.cells.push(Cell {
            item,
            color,
            name: name(items, id),
            count,
            have: item.map_or(0, held),
            put: None,
            take: actions.iter().position(|a| a.key == ship),
            take_label: tr("ui.site.console.ship"),
        });
    }
    out
}

/// 工程单：每样料一条量条，放不下的进读数页。
pub(super) fn orders(page: &SitePage, items: &ItemRegistry) -> Custom {
    let mut out = Custom::default();
    for (key, value) in &page.rows {
        let (Some(id), SiteValue::Text(text)) = (key.strip_prefix("exp_need_"), value) else {
            continue;
        };
        let Some(numbers) = pair(text) else {
            continue;
        };
        out.used.push("exp_need_");
        if out.meters.len() >= METERS {
            out.readouts.push((name(items, id), text.clone()));
            continue;
        }
        out.meters.push(Meter {
            item: None,
            label: name(items, id),
            value: text.clone(),
            ratio: ratio(numbers),
            tone: if numbers.0 >= numbers.1 {
                Tone::Running
            } else {
                Tone::Blocked
            },
        });
    }
    out
}
