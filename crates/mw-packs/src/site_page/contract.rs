//! 合同台和工地台的页面：签了哪张、各分项交到多少、送样情况、货款，以及能按的按钮。
//!
//! 带物品名的行把物品键写在冒号后面；分项名写在点号后面，客户端换成文案。

use super::{SiteAction, SitePage, SiteValue};
use mw_mod_contract::{Kind, LotView, OfficeState, OfficeView, Sample, SiteState, SiteView};

const DESK: &str = "base:contract_desk";
const SITE: &str = "base:contract_site";

pub(super) fn is_block(block: &str) -> bool {
    [DESK, SITE].contains(&mw_world::glow::base_name(block))
}

fn button(key: String) -> SiteAction {
    SiteAction {
        key: key.into(),
        target: "".into(),
        op: "".into(),
        args: "".into(),
    }
}

fn state(s: OfficeState) -> &'static str {
    match s {
        OfficeState::NoPower => "plant_power",
        OfficeState::Idle => "idle",
        OfficeState::NoBench => "contract_no_bench",
        OfficeState::Gathering => "running",
        OfficeState::Shipping => "contract_shipping",
        OfficeState::NoExit => "contract_no_exit",
    }
}

fn kind(k: Kind) -> &'static str {
    match k {
        Kind::Small => "contract_small",
        Kind::Large => "contract_large",
        Kind::Project => "contract_project",
    }
}

/// 还差 `left` 件时列一个放入按钮；手上有多少放多少，服务端按背包和格子余量截断。
fn put(page: &mut SitePage, item: &str, left: u64) {
    if left > 0 {
        page.add_put(item, u32::try_from(left).unwrap_or(u32::MAX));
    }
}

struct Page(SitePage);

impl Page {
    fn row(&mut self, key: String, value: SiteValue) {
        self.0.rows.push((key.into(), value));
    }

    fn text(&mut self, key: String, value: String) {
        self.row(key, SiteValue::Text(value));
    }

    fn key(&mut self, key: &str, value: String) {
        self.row(key.to_owned(), SiteValue::Key(value.into()));
    }
}

fn sample(s: Sample) -> String {
    match s {
        Sample::Batches => "contract_batches".into(),
        Sample::Collecting => "contract_collecting".into(),
        Sample::Testing(_) => "contract_testing".into(),
        Sample::Passed => "contract_passed".into(),
        Sample::Swapped => "contract_swapped".into(),
    }
}

fn lot(page: &mut Page, lot: &LotView) {
    let id = &lot.id;
    page.row(
        format!("contract_lot.{id}"),
        SiteValue::Key(sample(lot.sample).into()),
    );
    if let Sample::Testing(left) = lot.sample {
        page.text("contract_left".into(), left.div_ceil(1000).to_string());
    }
    if let Some(spec) = &lot.spec {
        page.key("contract_spec", format!("contract_spec_{spec}"));
    }
    for (item, need, ok, waiting) in &lot.items {
        let count = match waiting {
            0 => format!("{ok} / {need}"),
            n => format!("{ok} / {need} (+{n})"),
        };
        page.text(format!("contract_need:{item}"), count);
    }
    if let Some(swap) = &lot.swap {
        for (item, n) in swap {
            page.text(format!("contract_swapfor:{item}"), n.to_string());
        }
    }
    let mut add = |verb: &str, on: bool| {
        if on {
            page.0.actions.push(button(format!("{verb}:{id}")));
        }
    };
    add("contract_sample", lot.can_sample);
    add("contract_spec", lot.can_cycle);
    add("contract_swap", lot.swap.is_some());
}

/// 这张台子通着建成的干线时，页面上多一个乘车按钮。
pub fn with_ride(mut page: SitePage, rides: bool) -> SitePage {
    if rides {
        page.actions.push(button("contract_ride".to_owned()));
    }
    page
}

/// 合同台页面。
pub fn contract_page(view: &OfficeView) -> SitePage {
    let mut page = Page(SitePage {
        kind: "contract".into(),
        rows: Vec::new(),
        actions: Vec::new(),
    });
    page.key("contract_state", state(view.state).to_owned());
    page.text("contract_benches".into(), view.benches.to_string());
    let Some(id) = &view.contract else {
        page.key("contract_name", "contract_none".to_owned());
        return page.0;
    };
    page.key("contract_name", format!("contract_name_{id}"));
    if let Some(k) = view.kind {
        page.key("contract_kind", kind(k).to_owned());
    }
    if view.phase.1 > 1 {
        page.text(
            "contract_phase".into(),
            format!("{} / {}", view.phase.0, view.phase.1),
        );
    }
    if let Some(rule) = &view.site {
        page.text("contract_distance".into(), rule.distance.to_string());
        if rule.water {
            page.key("contract_water", "contract_water_needed".to_owned());
        }
        if let Some(y) = rule.altitude {
            page.text("contract_altitude".into(), y.to_string());
        }
        page.text(
            format!("contract_need:{}", rule.crate_item),
            view.crates.to_string(),
        );
    }
    for (item, n) in &view.reward {
        page.text(format!("contract_pay:{item}"), n.to_string());
    }
    for l in &view.lots {
        lot(&mut page, l);
    }
    if !view.signed {
        page.0
            .actions
            .insert(0, button(format!("contract_take:{id}")));
        if view.offered > 1 {
            page.0.actions.insert(1, button("contract_next".to_owned()));
        }
        // 没签之前分项只给看。
        page.0
            .actions
            .truncate(if view.offered > 1 { 2 } else { 1 });
    } else if view.can_cancel {
        // 还在收货：分项里没交够的料各给一个放入按钮。
        for (item, need, ok, waiting) in view.lots.iter().flat_map(|l| &l.items) {
            put(&mut page.0, item, need.saturating_sub(ok + waiting));
        }
        page.0.actions.push(button("contract_cancel".to_owned()));
    }
    page.0
}

/// 工地台页面。
pub fn contract_site_page(view: &SiteView) -> SitePage {
    let mut page = Page(SitePage {
        kind: "contract_site".into(),
        rows: Vec::new(),
        actions: Vec::new(),
    });
    let state = match view.state {
        SiteState::NoPower => "plant_power",
        SiteState::Waiting => "contract_waiting",
        SiteState::Receiving => "running",
    };
    page.key("contract_state", state.to_owned());
    let water = if view.water {
        "contract_wet"
    } else {
        "contract_dry"
    };
    page.key("contract_water", water.to_owned());
    for (id, phase, got, need) in &view.projects {
        page.key("contract_name", format!("contract_name_{id}"));
        page.text("contract_phase".into(), phase.to_string());
        page.text("contract_crates".into(), format!("{got} / {need}"));
    }
    if view.building > 0 {
        page.text("contract_building".into(), view.building.to_string());
    }
    for (item, left) in &view.wants {
        put(&mut page.0, item, *left);
    }
    page.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(page: &SitePage) -> Vec<&str> {
        page.actions.iter().map(|a| &*a.key).collect()
    }

    #[test]
    fn a_signed_desk_asks_for_what_is_still_missing() {
        let lot = LotView {
            id: "parts".into(),
            spec: None,
            items: vec![
                ("gear_steel".into(), 16, 4, 2),
                ("rod_steel".into(), 8, 8, 0),
            ],
            sample: Sample::Batches,
            can_cycle: false,
            can_sample: false,
            swap: None,
        };
        let view = OfficeView {
            state: OfficeState::Gathering,
            benches: 1,
            contract: Some("spares_steam".into()),
            signed: true,
            kind: Some(Kind::Small),
            phase: (1, 1),
            site: None,
            crates: 0,
            reward: Default::default(),
            lots: vec![lot],
            can_cancel: true,
            offered: 1,
        };
        assert_eq!(
            keys(&contract_page(&view)),
            ["put:gear_steel:10", "contract_cancel"]
        );
    }

    #[test]
    fn a_site_waiting_for_crates_asks_for_them() {
        let view = SiteView {
            state: SiteState::Receiving,
            water: false,
            projects: vec![("era_steam".into(), 1, 1, 4)],
            wants: vec![("era_power_crate".into(), 3)],
            building: 0,
        };
        assert_eq!(keys(&contract_site_page(&view)), ["put:era_power_crate:3"]);
    }
}
