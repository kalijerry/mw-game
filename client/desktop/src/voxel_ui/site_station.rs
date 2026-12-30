//! 发电站控制台的停堆按钮：页面给出哪一座设成多少，这里给那座堆芯发它自己的阀门设置。
//!
//! 单机直接设，联机发 `Configure` 命令到堆芯的位置，权限由服务端按那个位置核对。

use super::machine::KIND_CONFIGURE;
use super::{MachineCmd, VoxelUi};
use mw_play::{parse_station_core, parse_station_valve, SiteAction, SiteValue, SCRAM_ALL};
use mw_ui::i18n::{tr, tr_args};
use mw_world::Coord;

/// 发电站的告警定位与停堆按钮文字。
pub(super) fn label(key: &str) -> Option<String> {
    if bottleneck_pos(key).is_some() {
        return Some(tr("power.bottleneck.locate"));
    }
    if let Some((number, _, want)) = parse_station_valve(key) {
        let text = match want {
            0 => "ui.site.act.scram",
            _ => "ui.site.act.restart",
        };
        return Some(tr_args(text, &[("n", &number.to_string())]));
    }
    let (number, _, want) = parse_station_core(key)?;
    let text = match want {
        0 => "ui.site.act.scram_small",
        _ => "ui.site.act.restart_small",
    };
    Some(tr_args(text, &[("n", &number.to_string())]))
}

/// 发电站的停工汇总和逐台告警文字。
pub(super) fn row(key: &str, value: &SiteValue) -> Option<String> {
    if let ("station_bottlenecks_hidden", SiteValue::Text(count)) = (key, value) {
        return Some(format!("{} · {count}", tr("power.bottleneck.more")));
    }
    if let (Some([x, y, z]), SiteValue::Key(reason)) = (bottleneck_pos(key), value) {
        let reason = tr(reason);
        return Some(format!("{reason} · {x}, {y}, {z}"));
    }
    let (kind, n) = key.strip_prefix("station_idle.")?.rsplit_once('.')?;
    let SiteValue::Key(why) = value else {
        return None;
    };
    let why = tr(&format!("ui.site.value.{why}"));
    let line = format!("ui.site.row.station_idle.{kind}");
    Some(tr_args(&line, &[("n", n), ("v", &why)]))
}

/// 告警行和定位按钮共用的 64 位坐标。
pub(super) fn bottleneck_pos(key: &str) -> Option<[Coord; 3]> {
    let mut axes = key.strip_prefix("bottleneck:")?.split_whitespace();
    let pos = [
        axes.next()?.parse().ok()?,
        axes.next()?.parse().ok()?,
        axes.next()?.parse().ok()?,
    ];
    axes.next().is_none().then_some(pos)
}

/// 按下 `key` 要改的堆芯与设定；不是停堆按钮为空。
fn orders(key: &str, page: &[SiteAction]) -> Vec<([Coord; 3], u64)> {
    let one = |k: &str| {
        parse_station_valve(k)
            .or_else(|| parse_station_core(k))
            .map(|(_, pos, want)| (pos, want))
    };
    if key != SCRAM_ALL {
        return one(key).into_iter().collect();
    }
    let all = page.iter().filter_map(|a| one(&a.key));
    all.filter(|&(_, want)| want == 0).collect()
}

impl VoxelUi {
    /// 停堆或恢复。不是这类按钮返回 `None`，交给别的处理；否则返回失败提示（没有失败为空）。
    pub(super) fn press_station(
        &mut self,
        key: &str,
        page: &[SiteAction],
        remote: bool,
    ) -> Option<Option<String>> {
        let orders = orders(key, page);
        if orders.is_empty() {
            return None;
        }
        let mut failed = None;
        for (pos, want) in orders {
            if remote {
                self.local.machine_cmds.push(MachineCmd {
                    pos,
                    kind: KIND_CONFIGURE,
                    item: mw_play::valve_item(want),
                    count: 1,
                });
            } else {
                // 单机的阀门设置已删：本机找不到这台设备，记为已不在。
                let _ = want;
                failed = Some(tr("desk.vui.station_gone"));
            }
        }
        Some(failed)
    }
}

#[cfg(test)]
mod tests {
    use super::orders;
    use mw_play::SiteAction;

    #[test]
    fn stopping_everything_leaves_the_ones_already_stopped_alone() {
        let page: Vec<SiteAction> = [
            "scram_all",
            "valve:1:1 2 3:0",
            "valve:2:4 5 6:32000",
            "core:3:7 8 9:0",
            "core:4:10 11 12:1",
        ]
        .map(|key| SiteAction {
            key: key.into(),
            target: "".into(),
            op: "".into(),
            args: "".into(),
        })
        .into();
        assert_eq!(orders("scram_all", &page), [([1, 2, 3], 0), ([7, 8, 9], 0)]);
        assert_eq!(orders("valve:2:4 5 6:32000", &page), [([4, 5, 6], 32_000)]);
        assert_eq!(orders("core:4:10 11 12:1", &page), [([10, 11, 12], 1)]);
        assert!(orders("register", &page).is_empty());
        assert!(super::label("valve:1:1 2 3:0").is_some());
        assert!(super::label("core:3:7 8 9:0").is_some());
        assert!(super::label("core:4:10 11 12:1").is_some());
        assert!(super::label("register").is_none());
    }
}
