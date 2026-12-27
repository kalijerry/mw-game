//! 立体仓库操作台的页面：有几格货架、存着什么、正在发什么；停着时先说缺什么。
//!
//! 发货按钮的键就是要发的设置文本（`bay:<物品键>`，空键停发），客户端原样发给操作台。

pub(super) mod tether;
pub use tether::tether_page;

use super::{SiteAction, SitePage, SiteValue};
use mw_mod_highbay::{Stall, Stock, WarehouseView};

/// 操作台的方块名。
const DESK: &str = "base:warehouse_desk_t4";
/// 发货按钮的键前缀，与工厂设置命令相同。
const SHIP: &str = "bay:";
/// 最多列出和给按钮的货种数。
const LISTED: usize = 6;

pub(super) fn is_block(block: &str) -> bool {
    mw_world::glow::base_name(block) == DESK
}

fn reason(why: Stall) -> &'static str {
    match why {
        Stall::NoCrane => "bay_no_crane",
        Stall::NoRack => "bay_no_rack",
        Stall::Power => "plant_power",
        Stall::Full => "bay_full",
    }
}

fn top(stock: &Stock) -> Vec<(u32, u64)> {
    let mut all: Vec<(u32, u64)> = stock.iter().map(|(&i, &n)| (i, n)).collect();
    all.sort_by_key(|&(i, n)| (std::cmp::Reverse(n), i));
    all.truncate(LISTED);
    all
}

fn button(key: String) -> SiteAction {
    SiteAction {
        key: key.into(),
        target: "".into(),
        op: "".into(),
        args: "".into(),
    }
}

/// 操作台页面。`name` 把物品编号换成稳定键，查不到的不列。
pub fn bay_page(view: &WarehouseView, name: impl Fn(u32) -> Option<String>) -> SitePage {
    let text = SiteValue::Text;
    let state = view.stall.map_or("running", reason);
    let mut rows = vec![("bay_state".into(), SiteValue::Key(state.into()))];
    let mut row = |k: &'static str, v: SiteValue| rows.push((k.into(), v));
    row("bay_cells", text(format!("{} / {}", view.full, view.cells)));
    if let Some(key) = view.order.and_then(&name) {
        row("bay_order", SiteValue::Item(key));
    }
    let mut actions = Vec::new();
    for (item, n) in top(&view.stored) {
        if let Some(key) = name(item) {
            row("bay_stored", SiteValue::Item(key.clone()));
            row("bay_count", text(n.to_string()));
            actions.push(button(format!("{SHIP}{key}")));
        }
    }
    for (stock, what) in [
        (&view.inbound, "bay_inbound"),
        (&view.outbound, "bay_outbound"),
    ] {
        for (item, n) in top(stock) {
            if let Some(key) = name(item) {
                row(what, SiteValue::Item(key));
                row("bay_count", text(n.to_string()));
            }
        }
    }
    // 空仓库才给图纸按钮，搭好之后页面只管货。
    if view.cells == 0 && view.stored.is_empty() {
        actions.push(button("print_warehouse".to_owned()));
    }
    if view.order.is_some() {
        actions.push(button(SHIP.to_owned()));
    }
    SitePage {
        kind: "bay".into(),
        rows,
        actions,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_stored_item_gets_a_ship_button_and_an_order_can_be_stopped() {
        let view = WarehouseView {
            cells: 8,
            full: 2,
            stored: Stock::from([(1, 5), (2, 90)]),
            inbound: Stock::new(),
            outbound: Stock::new(),
            order: Some(2),
            stall: None,
            crane: None,
        };
        let page = bay_page(&view, |i| Some(format!("base:i{i}")));
        let keys: Vec<_> = page.actions.iter().map(|a| &*a.key).collect();
        assert_eq!(keys, ["bay:base:i2", "bay:base:i1", "bay:"]);
    }
}
