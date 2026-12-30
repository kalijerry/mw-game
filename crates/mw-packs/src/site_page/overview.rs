//! 控制台上的加工机器汇总和可定位告警，接在发电设备读数后面。

use super::{SiteAction, SitePage, SiteValue};
use mw_mod_machine::{MachineOverview, MachineStall};

fn reason(why: MachineStall) -> &'static str {
    match why {
        MachineStall::NoPower => "machine_no_power",
        MachineStall::Missing => "machine_missing",
        MachineStall::OutputBlocked => "station_output_blocked",
        MachineStall::Tank => "machine_tank",
        MachineStall::Tier => "machine_tier",
        MachineStall::Unserved => "machine_unserved",
        MachineStall::Switched => "station_turned_off",
        MachineStall::Empty => "machine_empty",
    }
}

/// 把加工机器的汇总接到控制台页面上；范围内没有机器时页面不变。
pub fn add_machine_rows(page: &mut SitePage, view: &MachineOverview) {
    if view.total == 0 {
        return;
    }
    // 只有加工机器时不再说“附近没有设备”。
    page.rows.retain(|(key, _)| key.as_ref() != "station_state");
    let count = SiteValue::Text(format!("{} / {}", view.running, view.total));
    page.rows.push(("station.machine".into(), count));
    for &(why, n, at) in &view.idle {
        let key = format!("station_idle.machine.{n}").into();
        page.rows.push((key, SiteValue::Key(reason(why).into())));
        if why.needs_attention() {
            let label = if n == 1 {
                "station_where"
            } else {
                "station_one_at"
            };
            let at = SiteValue::Text(format!("{} {} {}", at.x, at.y, at.z));
            page.rows.push((label.into(), at));
        }
    }
    for &(pos, reason) in &view.bottlenecks {
        let key = format!("bottleneck:{} {} {}", pos.x, pos.y, pos.z);
        page.rows
            .push((key.clone().into(), SiteValue::Key(reason.into())));
        page.actions.push(SiteAction {
            key: key.into(),
            target: "".into(),
            op: "".into(),
            args: "".into(),
        });
    }
    if view.bottlenecks_hidden > 0 {
        page.rows.push((
            "station_bottlenecks_hidden".into(),
            SiteValue::Text(view.bottlenecks_hidden.to_string()),
        ));
    }
}
