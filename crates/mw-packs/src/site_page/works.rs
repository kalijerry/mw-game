//! 统筹台、打包器和拆包器的页面。
//!
//! 带物品名的行和按钮把物品键写在冒号后面，客户端换成物品名再填进文案。

use super::endgame::{page as blank, text};
use super::{SiteAction, SitePage, SiteValue};
use mw_works::{DepotView, DeskState, DeskView, LineView};

const DESK: &str = "base:works_desk";
const PACKER: &str = "base:bulk_packer";
const UNPACKER: &str = "base:bulk_unpacker";
/// 各列最多的这么多行，免得页面太长。
const LISTED: usize = 6;

pub(super) fn is_block(block: &str) -> bool {
    [DESK, PACKER, UNPACKER].contains(&block)
}

fn state(s: DeskState) -> &'static str {
    match s {
        DeskState::NoPower => "works_no_power",
        DeskState::Spare => "works_spare",
        DeskState::NoFloor => "works_no_floor",
        DeskState::Idle => "idle",
        DeskState::Running => "running",
        DeskState::Short => "works_short",
        DeskState::NoMaker => "works_no_maker",
    }
}

fn button(key: String) -> SiteAction {
    SiteAction {
        key: key.into(),
        target: "".into(),
        op: "".into(),
        args: "".into(),
    }
}

fn named(p: &mut SitePage, what: &str, item: Option<String>, value: String) {
    if let Some(item) = item {
        let row = (format!("{what}:{item}").into(), SiteValue::Text(value));
        p.rows.push(row);
    }
}

fn line(l: &LineView) -> &'static str {
    match (l.waiting, l.slowest) {
        (true, _) => "works_line_wait",
        (_, true) => "works_line_slow",
        _ => "works_line",
    }
}

/// 统筹台页面。`name` 把物品编号换成稳定键，查不到的不列。
pub fn works_page(view: &DeskView, name: impl Fn(u32) -> Option<String>) -> SitePage {
    let mut p = blank("works_desk", state(view.state));
    text(&mut p, "works_floors", view.floors.to_string());
    for o in &view.orders {
        named(
            &mut p,
            "works_order",
            name(o.item),
            format!("{} / {}", o.made, o.qty),
        );
    }
    let mut lines: Vec<&LineView> = view.lines.iter().collect();
    lines.sort_by_key(|l| (!l.slowest, !l.waiting));
    for l in lines.into_iter().take(LISTED) {
        let at = l.floor;
        let value = format!("{} {} {} · {} + {}", at.x, at.y, at.z, l.left, l.in_work);
        named(&mut p, line(l), name(l.item), value);
    }
    for &(item, n) in view.short.iter().take(LISTED) {
        named(&mut p, "works_lack", name(item), n.to_string());
    }
    for &(item, n) in &view.reserves {
        named(&mut p, "works_kept", name(item), n.to_string());
    }
    let reserve = if view.reserve {
        "works_on"
    } else {
        "works_off"
    };
    p.rows
        .push(("works_reserve".into(), SiteValue::Key(reserve.into())));
    text(&mut p, "works_qty", view.qty.to_string());
    if view.state == DeskState::NoPower {
        return p;
    }
    let goods = view.choices.iter().filter_map(|&i| name(i));
    p.actions
        .extend(goods.map(|k| button(format!("works:{k}"))));
    let more = view.more.then_some("works_page");
    let undo = (!view.orders.is_empty()).then_some("works_cancel");
    let keys = more
        .into_iter()
        .chain(["works_qty", "works_reserve"])
        .chain(undo);
    p.actions.extend(keys.map(|k| button(k.into())));
    p
}

/// 打包器或拆包器页面。
pub fn depot_page(view: &DepotView, name: impl Fn(u32) -> Option<String>) -> SitePage {
    let kind = if view.packer {
        "works_packer"
    } else {
        "works_unpacker"
    };
    let state = if view.powered {
        "running"
    } else {
        "works_no_power"
    };
    let mut p = blank(kind, state);
    text(&mut p, "works_channel", view.channel.to_string());
    for &(item, n) in view.asks.iter().take(LISTED) {
        named(&mut p, "works_ask", name(item), n.to_string());
    }
    p.actions.push(button("works_channel".into()));
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_works::{Kind, Order};
    use mw_world::BlockPos;

    fn view(state: DeskState) -> DeskView {
        let line = |waiting, slowest| LineView {
            floor: BlockPos::new(1, 2, 3),
            item: 1,
            left: 8,
            in_work: 4,
            waiting,
            slowest,
        };
        DeskView {
            state,
            floors: 2,
            orders: vec![Order {
                item: 1,
                qty: 64,
                made: 12,
                kind: Kind::Own,
            }],
            lines: vec![line(false, false), line(true, false), line(false, true)],
            short: vec![(2, 9)],
            choices: vec![1, 9],
            more: true,
            qty: 64,
            reserve: true,
            reserves: vec![(1, 16)],
        }
    }

    fn name(i: u32) -> Option<String> {
        (i < 9).then(|| format!("thing{i}"))
    }

    #[test]
    fn the_desk_lists_orders_and_puts_the_slowest_hall_first() {
        let p = works_page(&view(DeskState::Running), name);
        let rows: Vec<_> = p.rows.iter().map(|r| r.0.as_ref()).collect();
        assert_eq!(
            rows[2..6],
            [
                "works_order:thing1",
                "works_line_slow:thing1",
                "works_line_wait:thing1",
                "works_line:thing1"
            ]
        );
        assert_eq!(p.rows[3].1, SiteValue::Text("1 2 3 · 8 + 4".into()));
        let keys: Vec<_> = p.actions.iter().map(|a| a.key.as_ref()).collect();
        let want = [
            "works:thing1",
            "works_page",
            "works_qty",
            "works_reserve",
            "works_cancel",
        ];
        assert_eq!(keys, want);
        assert!(works_page(&view(DeskState::NoPower), name)
            .actions
            .is_empty());
    }

    /// 每种状态、行和按钮在两份语言表里都有字，否则窗口只显示键名。
    #[test]
    fn every_state_row_and_button_has_words() {
        let states = [
            DeskState::NoPower,
            DeskState::Spare,
            DeskState::NoFloor,
            DeskState::Idle,
            DeskState::Running,
            DeskState::Short,
            DeskState::NoMaker,
        ];
        let mut pages: Vec<SitePage> = states.map(|s| works_page(&view(s), name)).into();
        let mut off = view(DeskState::Idle);
        off.reserve = false;
        pages.push(works_page(&off, name));
        for (packer, powered) in [(true, true), (false, false)] {
            let depot = DepotView {
                packer,
                powered,
                channel: 1,
                asks: vec![(1, 5)],
            };
            pages.push(depot_page(&depot, name));
        }
        for lang in [
            include_str!("../../../../assets/packs/default/lang/zh_cn.txt"),
            include_str!("../../../../assets/packs/default/lang/en_us.txt"),
        ] {
            let has = |group: &str, key: &str| {
                let key = key.split(':').next().unwrap_or(key);
                let line = format!("ui.site.{group}.{key} = ");
                assert!(lang.lines().any(|l| l.starts_with(&line)), "缺 {line}");
            };
            for p in &pages {
                has("title", &p.kind);
                for (key, value) in &p.rows {
                    has("row", key);
                    if let SiteValue::Key(word) = value {
                        has("value", word);
                    }
                }
                p.actions.iter().for_each(|a| has("act", &a.key));
            }
        }
    }
}
