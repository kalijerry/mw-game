//! 农区站点页：鱼塘、鱼篓、汁嘴、苗圃、集雨桶、农场管理器和温室（含种子库）。
//!
//! 除集雨桶（存水，不落物品）外，其余设备与农场管理器经 `Stocked` 把产物搬入宿主出货盘，
//! 由宿主通过 `SitePage::add_stock` 附加 `take:物品:件数` 取出按钮，走 `Kind::Take`
//! 安全入包（满包拒绝不吞物，并发争抢不重复发放）。

use super::{SiteAction, SitePage, SiteValue};
use mw_mod_farm::{
    zone_choices, FarmDeviceSnapshot, FarmDeviceView, FarmManagerSnapshot, FarmManagerView,
    GreenhouseSnapshot, DEVICE_BLOCKS, FARM_DEVICES_ID, FARM_MANAGER_ID, GREENHOUSE_BLOCKS,
    MANAGER_BLOCK,
};
use mw_runtime::{BlockPos, Coord, World};
use std::borrow::Cow;

type Rows = Vec<(Cow<'static, str>, SiteValue)>;

pub(super) fn is_block(name: &str) -> bool {
    name == MANAGER_BLOCK
        || DEVICE_BLOCKS
            .iter()
            .chain(&GREENHOUSE_BLOCKS)
            .any(|d| d.0 == name)
}

pub(super) fn describe(sim: &World, [x, y, z]: [Coord; 3]) -> Option<SitePage> {
    let pos = BlockPos::new(x, y, z);
    if let Some((_, views)) = sim.snapshot::<FarmDeviceSnapshot>() {
        if let Some(view) = views.get(&pos) {
            return Some(device(view));
        }
    }
    if let Some((_, views)) = sim.snapshot::<GreenhouseSnapshot>() {
        if let Some(view) = views.get(&pos) {
            return Some(super::greenhouse::page(view));
        }
    }
    let (_, views) = sim.snapshot::<FarmManagerSnapshot>()?;
    views.get(&pos).map(|v| manager(v))
}

pub(super) fn text(v: impl ToString) -> SiteValue {
    SiteValue::Text(v.to_string())
}

pub(super) fn act(
    key: impl Into<Cow<'static, str>>,
    target: &'static str,
    op: &'static str,
    args: impl Into<Cow<'static, str>>,
) -> SiteAction {
    SiteAction {
        key: key.into(),
        target: target.into(),
        op: op.into(),
        args: args.into(),
    }
}

fn device(view: &FarmDeviceView) -> SitePage {
    let at = |key, op, args: &'static str| act(key, FARM_DEVICES_ID, op, args);
    let mut rows: Rows = Vec::new();
    let mut actions = Vec::new();
    let (needs_around, supply) = match view.kind {
        "pond" | "large_pond" => {
            actions.push(at("feed", "feed", "4"));
            (true, Some("feed"))
        }
        "nursery" => {
            actions.push(at("water", "water", "4"));
            actions.push(at(
                "load_oak_birch",
                "load",
                "base:sapling_oak base:sapling_birch",
            ));
            actions.push(at(
                "load_pine_maple",
                "load",
                "base:sapling_pine base:sapling_maple",
            ));
            (false, Some("water"))
        }
        "rain_catcher" => (false, None),
        _ => (true, None),
    };
    if needs_around {
        // 不符合时直接说缺什么。
        let state = match view.kind {
            _ if view.placed_well => "placed_ok",
            "pond" => "placed_need_pond",
            "large_pond" => "placed_need_large_pond",
            "trap" => "placed_need_trap",
            "sap_tap" => "placed_need_sap_tap",
            _ => "placed_bad",
        };
        rows.push(("farm_place".into(), SiteValue::Key(state.into())));
    }
    if let Some(what) = supply {
        rows.push((format!("farm_{what}").into(), text(view.supply)));
    }
    rows.push(("farm_pending".into(), text(view.pending)));
    rows.push(("farm_progress".into(), text(view.progress_ms / 1000)));
    let ready_output = match view.kind {
        "pond" | "large_pond" | "trap" if view.pending > 0 => {
            Some(format!("fish_raw ×{}", view.pending))
        }
        "sap_tap" if view.pending >= 4 => Some(format!("syrup_maple ×{}", view.pending / 4)),
        "nursery" if view.pending > 0 => Some(format!("sapling ×{}", view.pending)),
        _ => None,
    };
    rows.push((
        "farm_outputs".into(),
        ready_output.map_or_else(|| SiteValue::Key("empty".into()), SiteValue::Text),
    ));
    SitePage {
        kind: view.kind.into(),
        rows,
        actions,
    }
}

fn manager(view: &FarmManagerView) -> SitePage {
    let at = |key: String, op, args: String| act(key, FARM_MANAGER_ID, op, args);
    let outputs: Vec<String> = view
        .outputs
        .iter()
        .map(|(id, n)| format!("{id} ×{n}"))
        .collect();
    let mut rows: Rows = vec![
        (
            "farm_cells".into(),
            text(format!("{} / {}", view.planted, view.cells)),
        ),
        ("farm_fertilizer".into(), text(view.fertilizer)),
        ("farm_water_micro".into(), text(view.water_micro)),
        (
            "farm_outputs".into(),
            if outputs.is_empty() {
                SiteValue::Key("empty".into())
            } else {
                text(outputs.join("，"))
            },
        ),
    ];
    let mut actions = vec![
        // 装模块走工厂的放入命令（扣背包），装满后不再给按钮。
        act("put:farm_module_crop_t2:1", "", "", String::new()),
        act("put:farm_module_tree_t2:1", "", "", String::new()),
        at("remove_module".into(), "module", "remove".into()),
        at("fertilize".into(), "supply", "4 0".into()),
        at("irrigate".into(), "supply", "0 1000".into()),
    ];
    for (i, zone) in view.zones.iter().enumerate() {
        let names = zone_choices(zone.trees);
        if names.is_empty() {
            continue;
        }
        let current = zone
            .choice
            .as_ref()
            .and_then(|c| names.iter().position(|n| n == c));
        let next = &names[current.map_or(0, |c| (c + 1) % names.len())];
        let value = zone
            .choice
            .as_deref()
            .map_or("zone_none", |c| c.strip_prefix("base:").unwrap_or(c));
        rows.push((
            format!("farm_zone{i}").into(),
            SiteValue::Key(value.to_owned().into()),
        ));
        actions.push(at(format!("zone{i}"), "zone", format!("{i} {next}")));
    }
    SitePage {
        kind: "farm_manager".into(),
        rows,
        actions,
    }
}
