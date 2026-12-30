//! 站点页内容：宿主无关地描述“这座站点现在怎样、能按哪些按钮”。
//! 只给稳定键和数值，文字由客户端本地化；按钮是一条站点命令。新站点在 [`describe_site`] 登记。

#[cfg(feature = "magic")]
mod altar;
#[cfg(feature = "plant")]
mod antimatter;
#[cfg(feature = "husbandry")]
mod apiary;
#[cfg(feature = "magic")]
mod augment;
#[cfg(feature = "plant")]
mod bay;
#[cfg(feature = "magic")]
mod beam;
#[cfg(feature = "plant")]
mod beamline;
#[cfg(feature = "plant")]
mod bench;
mod blocks;
mod buttons;
#[cfg(feature = "magic")]
mod charger;
#[cfg(feature = "plant")]
mod compute;
#[cfg(feature = "plant")]
mod contract;
#[cfg(feature = "plant")]
mod control_room;
#[cfg(feature = "plant")]
mod dock;
#[cfg(feature = "machine")]
mod endgame;
#[cfg(feature = "expedition")]
mod expedition;
#[cfg(feature = "farm")]
mod farm;
#[cfg(feature = "magic")]
mod garden;
#[cfg(feature = "magic")]
mod generator;
#[cfg(feature = "machine")]
mod gravity;
#[cfg(feature = "farm")]
mod greenhouse;
#[cfg(feature = "plant")]
mod haul;
#[cfg(feature = "research")]
mod industry_research;
#[cfg(feature = "magic")]
mod infusion;
#[cfg(feature = "diet")]
mod kitchen;
#[cfg(feature = "culture")]
mod lab;
#[cfg(feature = "culture")]
mod lab_parts;
#[cfg(feature = "magic")]
mod lattice;
#[cfg(feature = "plant")]
mod launch;
#[cfg(feature = "magic")]
mod life;
#[cfg(feature = "magic")]
mod magic;
#[cfg(feature = "magic")]
mod magic_net;
#[cfg(feature = "magic")]
mod net_lab;
#[cfg(all(feature = "machine", feature = "powerplant"))]
mod overview;
#[cfg(feature = "plant")]
mod park;
#[cfg(feature = "powerplant")]
mod part;
#[cfg(feature = "plant")]
mod piece;
#[cfg(feature = "plant")]
mod plant;
#[cfg(feature = "magic")]
mod planter;
#[cfg(feature = "blocks")]
mod puzzle;
#[cfg(all(feature = "machine", feature = "powerplant"))]
mod radio;
#[cfg(feature = "plant")]
mod rail;
#[cfg(feature = "magic")]
mod research;
#[cfg(feature = "powerplant")]
mod station;
#[cfg(feature = "magic")]
mod textile;
#[cfg(feature = "machine")]
mod warp_gate;
#[cfg(feature = "machine")]
mod warp_supply;
mod wire;
#[cfg(feature = "machine")]
mod works;

#[cfg(feature = "plant")]
pub use antimatter::{antimatter_dock_page, antimatter_page};
#[cfg(feature = "plant")]
pub use bay::{bay_page, tether_page};
#[cfg(feature = "plant")]
pub use beamline::beam_page;
#[cfg(feature = "plant")]
pub use bench::add_bench;
pub use blocks::has_site_page;
#[cfg(feature = "machine")]
pub(crate) use blocks::unfaced;
pub use buttons::{parse_draw, parse_put, parse_take};
#[cfg(feature = "plant")]
pub use compute::compute_page;
#[cfg(feature = "plant")]
pub use contract::{contract_page, contract_site_page, with_ride};
#[cfg(feature = "plant")]
pub use control_room::{control_room_page, ControlLoop};
#[cfg(feature = "plant")]
pub use dock::dock_page;
#[cfg(feature = "machine")]
pub use endgame::{dense_works_page, endgame_page, hot_line_page, quantum_page};
#[cfg(feature = "plant")]
pub use haul::haul_page;
#[cfg(feature = "plant")]
pub use launch::launch_page;
#[cfg(all(feature = "machine", feature = "powerplant"))]
pub use overview::add_machine_rows;
#[cfg(feature = "plant")]
pub use park::park_page;
#[cfg(feature = "powerplant")]
pub use part::part_page;
#[cfg(feature = "plant")]
pub use piece::{lone_page, piece_page, SWITCH_OFF, SWITCH_ON};
#[cfg(feature = "plant")]
pub use plant::{gap_cell, open_door_cell, plant_page};
#[cfg(all(feature = "machine", feature = "powerplant"))]
pub use radio::{radio_antenna_page, radio_console_page, radio_terminal_page, RadioStation};
#[cfg(feature = "plant")]
pub use rail::rail_page;
#[cfg(feature = "powerplant")]
pub use station::{parse_station_core, parse_station_valve, station_page, SCRAM_ALL};
#[cfg(feature = "machine")]
pub use works::{depot_page, works_page};

use mw_runtime::{Coord, World};
use std::borrow::Cow;

/// 一行的值：原样显示的文本，或需要本地化的键。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SiteValue {
    /// 数字、清单等原样文本。
    Text(String),
    /// 状态词的稳定键，例如 `busy`。
    Key(Cow<'static, str>),
    /// 物品的稳定键，客户端换成物品名。
    Item(String),
    /// 流体的稳定键，客户端换成流体名。
    Fluid(String),
}

/// 一个按钮对应的站点命令。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteAction {
    /// 按钮的稳定键。
    pub key: Cow<'static, str>,
    /// 站点模块目标名。联机客户端解码出的按钮这三项为空，只回传 `key`。
    pub target: Cow<'static, str>,
    /// 操作名。
    pub op: Cow<'static, str>,
    /// 坐标之后的参数。
    pub args: Cow<'static, str>,
}

/// 一页站点内容。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SitePage {
    /// 站点种类键，例如 `lab`。
    pub kind: Cow<'static, str>,
    /// 状态行：行键与值。
    pub rows: Vec<(Cow<'static, str>, SiteValue)>,
    /// 按钮。
    pub actions: Vec<SiteAction>,
}

/// 描述 `pos` 处的站点；没有站点或该种类还没有页面时返回 `None`。
pub fn describe_site(sim: &World, pos: [Coord; 3]) -> Option<SitePage> {
    #[cfg(feature = "culture")]
    if let Some(page) = lab::describe(sim, pos) {
        return Some(page);
    }
    #[cfg(feature = "farm")]
    if let Some(page) = farm::describe(sim, pos) {
        return Some(page);
    }
    #[cfg(feature = "expedition")]
    if let Some(page) = expedition::describe(sim, pos) {
        return Some(page);
    }
    #[cfg(feature = "blocks")]
    if let Some(page) = puzzle::describe(sim, pos) {
        return Some(page);
    }
    #[cfg(feature = "magic")]
    if let Some(page) = life::describe(sim, pos) {
        return Some(page);
    }
    #[cfg(feature = "magic")]
    if let Some(page) = magic::describe(sim, pos) {
        return Some(page);
    }
    #[cfg(feature = "magic")]
    if let Some(page) = generator::describe(sim, pos) {
        return Some(page);
    }
    #[cfg(feature = "magic")]
    if let Some(page) = garden::describe(sim, pos) {
        return Some(page);
    }
    #[cfg(feature = "magic")]
    if let Some(page) = planter::describe(sim, pos) {
        return Some(page);
    }
    #[cfg(feature = "magic")]
    if let Some(page) = lattice::describe(sim, pos) {
        return Some(page);
    }
    #[cfg(feature = "magic")]
    if let Some(page) = beam::describe(sim, pos) {
        return Some(page);
    }
    #[cfg(feature = "magic")]
    if let Some(page) = altar::describe(sim, pos) {
        return Some(page);
    }
    #[cfg(feature = "magic")]
    if let Some(page) = textile::describe(sim, pos) {
        return Some(page);
    }
    #[cfg(feature = "magic")]
    if let Some(page) = charger::describe(sim, pos) {
        return Some(page);
    }
    #[cfg(feature = "magic")]
    if let Some(page) = augment::describe(sim, pos) {
        return Some(page);
    }
    #[cfg(feature = "magic")]
    if let Some(page) = infusion::describe(sim, pos) {
        return Some(page);
    }
    #[cfg(feature = "magic")]
    if let Some(page) = magic_net::describe(sim, pos) {
        return Some(page);
    }
    #[cfg(feature = "magic")]
    if let Some(page) = net_lab::describe(sim, pos) {
        return Some(page);
    }
    #[cfg(feature = "magic")]
    if let Some(page) = research::page(sim, pos) {
        return Some(page);
    }
    #[cfg(feature = "research")]
    if let Some(page) = industry_research::describe(sim, pos) {
        return Some(page);
    }
    #[cfg(feature = "diet")]
    if let Some(page) = kitchen::describe(sim, pos) {
        return Some(page);
    }
    #[cfg(feature = "husbandry")]
    if let Some(page) = apiary::describe(sim, pos) {
        return Some(page);
    }
    let _ = (sim, pos);
    None
}

/// `pos` 处页面上键为 `key` 的按钮；页面上没有的按钮不能按。
pub fn site_action(sim: &World, pos: [Coord; 3], key: &str) -> Option<SiteAction> {
    // 预设卡的套用不在页面上，单独认。
    #[cfg(feature = "magic")]
    if let Some(id) = key.strip_prefix(crate::ARM_CARD_KEY) {
        let takes = crate::arm_card(sim, pos).is_some_and(|(takes, _)| takes);
        return takes.then(|| magic::card_action(id));
    }
    describe_site(sim, pos)?
        .actions
        .into_iter()
        .find(|a| a.key == key)
}
