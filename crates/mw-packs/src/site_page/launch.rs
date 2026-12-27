//! 发射场的页面：右键发射台、塔架、转运坞或控制台都开这一页。先说缺什么，再说火箭到哪一步、天上有什么。
//!
//! 按钮键就是要发的设置文本（`launch:<动作>`），客户端原样发回来。

use super::{SiteAction, SitePage, SiteValue};
use mw_mod_launch::{Phase, SiteStall, SiteView, TICK_MS};

/// 发射场四种方块的名字。
const BLOCKS: [&str; 4] = [
    "base:launch_pad_t6",
    "base:launch_tower_t6",
    "base:crawler_dock_t6",
    "base:launch_desk_t6",
];
/// 天上的飞行最多列这么多趟。
const LISTED: usize = 6;

pub(super) fn is_block(block: &str) -> bool {
    BLOCKS.contains(&mw_world::glow::base_name(block))
}

fn reason(why: SiteStall) -> &'static str {
    match why {
        SiteStall::NoTower => "launch_no_tower",
        SiteStall::NoDock => "launch_no_dock",
        SiteStall::NoDesk => "launch_no_desk",
        SiteStall::Power => "plant_power",
        SiteStall::BayFull => "launch_bay_full",
        SiteStall::NoRocket => "launch_no_rocket",
        SiteStall::NoFuel => "launch_no_fuel",
        SiteStall::Held => "launch_held",
    }
}

fn step(phase: Phase) -> &'static str {
    match phase {
        Phase::Empty => "launch_landing",
        Phase::Roll { .. } => "launch_roll",
        Phase::Fuel { .. } => "launch_fuel",
        Phase::Count { .. } => "launch_count",
        Phase::Climb { .. } => "launch_climb",
    }
}

fn button(order: &str) -> SiteAction {
    SiteAction {
        key: format!("launch:{order}").into(),
        target: "".into(),
        op: "".into(),
        args: "".into(),
    }
}

/// 发射场的页面。`rocket` 把型号序号换成火箭的稳定键，`name` 把物品编号换成稳定键；查不到的不列。
/// 没配上发射台的配套传 `None`，页面只说该放到哪。
pub fn launch_page(
    view: Option<&SiteView>,
    rocket: impl Fn(u8) -> Option<String>,
    name: impl Fn(u32) -> Option<String>,
) -> SitePage {
    let mut rows = Vec::new();
    let mut row = |k: &'static str, v: SiteValue| rows.push((k.into(), v));
    let Some(view) = view else {
        row("launch_state", SiteValue::Key("launch_no_pad".into()));
        return SitePage {
            kind: "launch".into(),
            rows,
            actions: Vec::new(),
        };
    };
    let text = |n: u64| SiteValue::Text(n.to_string());
    let seconds = |ticks: u64| text((ticks * TICK_MS).div_ceil(1000));
    let state = &view.state;
    let now = view.stall.map_or(step(state.phase), reason);
    row("launch_state", SiteValue::Key(now.into()));
    let mut on_pad = |kind: u8| {
        if let Some(key) = rocket(kind) {
            row("launch_rocket", SiteValue::Item(key));
        }
    };
    match state.phase {
        Phase::Empty => {}
        Phase::Roll { kind, left } => {
            on_pad(kind);
            row("launch_road", seconds(left));
        }
        Phase::Fuel { kind, cans, .. } => {
            on_pad(kind);
            let done = format!("{cans} / {}", state.need);
            row("launch_filled", SiteValue::Text(done));
        }
        Phase::Count { kind, left } => {
            on_pad(kind);
            row("launch_clock", seconds(left));
        }
        Phase::Climb { kind, .. } => on_pad(kind),
    }
    row("launch_tank", text(state.tank));
    let orbit = state.orbit;
    let attached = |bit: u8| {
        if orbit.modules & bit != 0 {
            "1"
        } else {
            "0"
        }
    };
    let modules = [1, 2, 4, 8].map(attached).join(" / ");
    row("launch_modules", SiteValue::Text(modules));
    row("launch_power_batches", text(orbit.power));
    row("launch_air_batches", text(orbit.oxygen));
    for f in state.flights.iter().take(LISTED) {
        if f.left == 0 {
            if let Some(key) = rocket(f.kind) {
                row("launch_wait_orbit", SiteValue::Item(key));
            }
            continue;
        }
        let what = if f.booster {
            "launch_booster"
        } else {
            "launch_capsule"
        };
        row(what, seconds(f.left));
    }
    for (&item, &n) in state.bay.iter().take(LISTED) {
        if let Some(key) = name(item) {
            row("launch_back", SiteValue::Item(key));
            row("launch_back_count", text(n));
        }
    }
    let mut actions = vec![button(if state.hold { "auto" } else { "hold" })];
    if view.stall == Some(SiteStall::Held) {
        actions.insert(0, button("go"));
    }
    SitePage {
        kind: "launch".into(),
        rows,
        actions,
    }
}
