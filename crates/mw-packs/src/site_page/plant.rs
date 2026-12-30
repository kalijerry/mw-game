//! 厂房终端的页面：先说卡在哪、怎么解决，再列洁净度、台数和用电。
//!
//! 厂房状态不在站点模拟里，由工厂宿主查出 [`HallView`] 交进来；单机与服务端用同一份。

use super::{SiteAction, SitePage, SiteValue};
use mw_mod_plant::{Capability, Cause, HallView, Missing, Module, Stall};
use mw_world::BlockPos;
use std::borrow::Cow;

/// 终端方块名的前缀，后接厂房类型。
const TERMINAL: &str = "base:plant_terminal_";
/// 缺口一行一个坐标，最多列这么多行，其余只报总数。
const GAP_ROWS: usize = 8;
/// 最多列几道出废品的工序。
/// 洁净度到这个百分数就满产。
const FULL_CLEAN: u8 = 99;
const LOSS_ROWS: usize = 3;
/// 缺的料最多列几样。页面能滚动；总装厂一类要十几样外购料，列少了末道缺什么就看不到。
const SHORT_ROWS: usize = 24;
const GAP: &str = "plant_gap";
const OPEN_DOOR: &str = "plant_open_door";
/// 最多列出这么多扇敞开的门；门数仍报总数。
const DOOR_ROWS: usize = 8;

pub(super) fn is_block(block: &str) -> bool {
    block.starts_with(TERMINAL)
}

fn capability(c: Capability) -> &'static str {
    match c {
        Capability::Filter(_) => "plant_need_filter",
        Capability::Exhaust => "plant_need_exhaust",
        Capability::Scrubbing => "plant_need_scrubbing",
        Capability::Climate => "plant_need_climate",
        Capability::Antistatic => "plant_need_antistatic",
        Capability::Pressure => "plant_need_pressure",
        Capability::BlastProof => "plant_need_blast",
    }
}

/// 缺某种配套组件的说法；工序段直接写它的名字。
pub(super) fn lacking(m: Module) -> SiteValue {
    let key = match m {
        Module::Control => "piece_no_control",
        Module::Power => "piece_no_power",
        Module::Loader => "piece_no_loader",
        Module::Furnace => "piece_no_furnace",
        Module::Cooler => "piece_no_cooler",
        Module::Pump => "piece_no_pump",
        Module::Stage(name) => return SiteValue::Item(name.into()),
    };
    SiteValue::Key(key.into())
}

fn stall(s: Option<Stall>) -> SiteValue {
    let key = match s {
        None => "running",
        Some(Stall::Open) => "plant_open",
        Some(Stall::Checking) => "plant_checking",
        Some(Stall::Conditions) => "plant_conditions",
        Some(Stall::DoorOpen) => "plant_door",
        Some(Stall::Power) => "plant_power",
        Some(Stall::Dirty) => "plant_dirty",
        Some(Stall::NoDevices) => "plant_empty",
        Some(Stall::Trial) => "plant_on_trial",
        Some(Stall::Module(m)) => return lacking(m),
        Some(Stall::SwitchedOff) => "piece_off",
        Some(Stall::OffLane) => "plant_off_lane",
        Some(Stall::Exposed) => "plant_exposed",
        Some(Stall::Spark) => "plant_spark",
        Some(Stall::Shaken) => "plant_shaken",
        Some(Stall::Shared(_)) => "plant_shared",
        Some(Stall::Input(_)) => "plant_input",
        Some(Stall::Output(_)) => "plant_output",
    };
    SiteValue::Key(key.into())
}

/// 物料行的值。
fn good((key, fluid): (String, bool)) -> SiteValue {
    match fluid {
        true => SiteValue::Fluid(key),
        false => SiteValue::Item(key),
    }
}

/// 瓶颈那几行：哪道工序、为什么、几道在等它。`res` 是原因里那种料的稳定键与是否流体。
fn neck(view: &HallView, res: Option<(String, bool)>) -> Vec<(Cow<'static, str>, SiteValue)> {
    let Some(neck) = &view.bottleneck else {
        return Vec::new();
    };
    let cause = match neck.cause {
        Cause::Full => (
            "plant_neck_full",
            SiteValue::Text(format!("{}%", neck.load)),
        ),
        Cause::Input(_) => match res {
            Some(res) => ("plant_neck_input", good(res)),
            None => return Vec::new(),
        },
        Cause::Output(_) => match res {
            Some(res) => ("plant_neck_output", good(res)),
            None => return Vec::new(),
        },
    };
    let mut rows = vec![
        ("plant_neck".into(), SiteValue::Item(neck.model.clone())),
        (cause.0.into(), cause.1),
    ];
    if neck.waiters > 0 {
        let n = SiteValue::Text(neck.waiters.to_string());
        rows.push(("plant_neck_waiters".into(), n));
    }
    rows
}

/// 厂房页面。`short` 是缺的或堵住的那种料的稳定键与是否流体，`neck_res` 是瓶颈原因里的那种料。
/// `prints` 是这种终端能用的图纸，厂房还没成形或里面还没有设备时各给一个按钮。
pub fn plant_page(
    view: &HallView,
    short: Vec<(String, bool)>,
    neck_res: Option<(String, bool)>,
    prints: &[&str],
) -> SitePage {
    let inspect_air = view.formed
        && !view.checking
        && view.required > 0
        && !matches!(view.stall, Some(Stall::Checking | Stall::Shared(_)));
    let filter_short = view
        .filter_ceiling
        .filter(|&ceiling| inspect_air && ceiling < view.required);
    let mut rows = vec![("plant_state".into(), stall(view.stall))];
    if inspect_air {
        let status = air_status(view, filter_short);
        rows.push(("plant_air_check".into(), SiteValue::Key(status.into())));
        if let Some(ms) = view.filter_outage_ms {
            let seconds = format!("{}.{:03}", ms / 1_000, ms % 1_000);
            let seconds = seconds.trim_end_matches('0').trim_end_matches('.');
            rows.push((
                "plant_filter_outage".into(),
                SiteValue::Text(seconds.to_owned()),
            ));
        }
        for p in view.open_door_coords.iter().take(DOOR_ROWS) {
            let value = SiteValue::Text(format!("{} {} {}", p.x, p.y, p.z));
            rows.push((OPEN_DOOR.into(), value));
        }
    }
    let mut text = |key: &'static str, v: String| rows.push((key.into(), SiteValue::Text(v)));
    if !view.gaps.is_empty() {
        text("plant_gaps", view.gaps.len().to_string());
    }
    for p in view.gaps.iter().take(GAP_ROWS) {
        text(GAP, format!("{} {} {}", p.x, p.y, p.z));
    }
    for m in &view.missing {
        match *m {
            Missing::Points {
                capability: c,
                have,
                need,
            } => text(capability(c), format!("{have} / {need}")),
            Missing::Grade { .. } if filter_short.is_some() => {}
            Missing::Grade { ceiling, need } => {
                text("plant_need_grade", format!("{ceiling}% / {need}%"));
            }
            Missing::TooDeep(depth) => text("plant_too_deep", depth.to_string()),
        }
    }
    if let Some(ceiling) = filter_short {
        text(
            "plant_need_grade",
            format!("{ceiling}% / {}%", view.required),
        );
    }
    if view.formed {
        if view.required > 0 {
            let clean = format!("{}% / {}%", view.cleanliness, view.required);
            text("plant_clean", clean);
        }
        if view.open_doors > 0 {
            text("plant_doors", view.open_doors.to_string());
        }
        text("plant_devices", format!("{} / {}", view.busy, view.devices));
        text("plant_demand", view.demand.to_string());
    }
    if view.trial > 0 {
        text("plant_trial", view.trial.to_string());
    }
    let rates = [("plant_before", view.before), ("plant_after", view.after)];
    for (key, rate) in rates {
        if let Some(r) = rate {
            text(key, format!("{} / {} / {}", r.made, r.power, r.lost));
        }
    }
    // 试产完到记满第一分钟之间，说明“改造后”什么时候出数。
    if view.trial == 0 && view.before.is_some() && view.after.is_none() {
        let wait = SiteValue::Key("plant_after_wait".into());
        rows.push(("plant_after_pending".into(), wait));
    }
    // 哪道工序在出废品、怎么改：靠工艺卡的设备洁净度够了还出就是没固化卡，别的设备只看洁净度。
    for (model, lost, carded) in view.losses.iter().take(LOSS_ROWS) {
        rows.push(("plant_loss_at".into(), SiteValue::Item(model.clone())));
        rows.push(("plant_loss".into(), SiteValue::Text(lost.to_string())));
        let hint = match *carded && view.cleanliness >= FULL_CLEAN {
            true => "plant_hint_card",
            false => "plant_hint_clean",
        };
        rows.push(("plant_hint".into(), SiteValue::Key(hint.into())));
    }
    // 换上的新工位占地不同，原来的配套可能够不着：别的工位还在干活时停工原因里看不到。
    if let Some(m) = view.unready {
        rows.insert(1, ("plant_unready".into(), lacking(m)));
    }
    let label = match view.stall {
        Some(Stall::Input(_)) => Some("plant_short"),
        Some(Stall::Output(_)) => Some("plant_blocked"),
        None => Some("plant_waiting"),
        Some(_) => None,
    };
    if let Some(label) = label {
        let named = short.into_iter().take(SHORT_ROWS);
        let named = named.map(|res| (label.into(), good(res)));
        rows.splice(1..1, named);
    }
    // 整厂停着时看停工原因，旧记录不摆出来。
    if view.stall.is_none() {
        rows.extend(neck(view, neck_res));
    }
    SitePage {
        kind: "plant".into(),
        rows,
        actions: { prints.iter() }
            .filter(|_| !view.formed || view.devices == 0)
            .map(|id| SiteAction {
                key: format!("print_{id}").into(),
                target: "".into(),
                op: "".into(),
                args: "".into(),
            })
            .collect(),
    }
}

/// 用实测洁净度和已有停工原因解释当前洁净状态。
fn air_status(view: &HallView, filter_short: Option<u8>) -> &'static str {
    if view.cleanliness >= view.required {
        "plant_air_ready"
    } else if view.open_doors > 0 {
        "plant_air_close_doors"
    } else if filter_short == Some(0) {
        "plant_air_install_filter"
    } else if filter_short.is_some() {
        "plant_air_improve_filter"
    } else if view.stall == Some(Stall::Power) {
        "plant_air_check_power"
    } else {
        "plant_air_recover"
    }
}

/// 页面上一行若是缺口坐标，解出那一格，客户端据此在世界里高亮。
pub fn gap_cell(key: &str, value: &SiteValue) -> Option<BlockPos> {
    (key == GAP).then_some(())?;
    cell(value)
}

/// 页面上一行若是影响洁净度的敞开门坐标，解出那一格。
pub fn open_door_cell(key: &str, value: &SiteValue) -> Option<BlockPos> {
    (key == OPEN_DOOR).then_some(())?;
    cell(value)
}

fn cell(value: &SiteValue) -> Option<BlockPos> {
    let SiteValue::Text(text) = value else {
        return None;
    };
    let mut parts = text.split(' ').map(|v| v.parse().ok());
    let mut next = || parts.next()?;
    Some(BlockPos::new(next()?, next()?, next()?))
}

#[cfg(test)]
mod tests;
