//! 无线天线、终端和控制台的页面。

use super::{add_machine_rows, SiteAction, SitePage, SiteValue};
use mw_mod_machine::{AntennaState, MachineOverview, Remote};
use mw_mod_powerplant::StationView;
use mw_radio::{Band, Payload, Size};
use mw_runtime::Coord;

fn page(kind: &'static str) -> SitePage {
    SitePage {
        kind: kind.into(),
        rows: Vec::new(),
        actions: Vec::new(),
    }
}

fn row(page: &mut SitePage, key: &'static str, value: SiteValue) {
    page.rows.push((key.into(), value));
}

fn word(page: &mut SitePage, key: &'static str, value: &'static str) {
    row(page, key, SiteValue::Key(value.into()));
}

fn button(page: &mut SitePage, key: String) {
    page.actions.push(SiteAction {
        key: key.into(),
        target: "".into(),
        op: "".into(),
        args: "".into(),
    });
}

fn at([x, y, z]: [Coord; 3]) -> SiteValue {
    SiteValue::Text(format!("{x} {y} {z}"))
}

/// 是不是天线、控制台或终端。
pub(super) fn is_block(name: &str) -> bool {
    let name = name.strip_prefix("base:").unwrap_or(name);
    name == mw_mod_machine::RADIO_CONSOLE
        || name == mw_mod_machine::RADIO_TERMINAL
        || [
            "antenna_low",
            "antenna_mid",
            "antenna_high",
            "dish_low",
            "dish_mid",
            "dish_high",
        ]
        .contains(&name)
}

/// 一座天线：频段、大小、频道和通不通。
pub fn radio_antenna_page(state: &AntennaState) -> SitePage {
    let mut p = page("radio_antenna");
    let band = match state.band {
        Band::Low => "band_low",
        Band::Mid => "band_mid",
        Band::High => "band_high",
    };
    word(&mut p, "radio.band", band);
    let size = match state.size {
        Size::Whip => "antenna_whip",
        Size::Dish => "antenna_dish",
    };
    word(&mut p, "radio.size", size);
    let channel = SiteValue::Text((state.channel + 1).to_string());
    row(&mut p, "radio.channel", channel);
    match (state.jammed, state.unsurveyed) {
        (true, _) => word(&mut p, "radio.state", "radio_jammed"),
        (false, None) => word(&mut p, "radio.state", "radio_alone"),
        (false, Some(0)) => word(&mut p, "radio.state", "radio_surveyed"),
        (false, Some(n)) => row(&mut p, "radio.unsurveyed", SiteValue::Text(n.to_string())),
    }
    button(&mut p, "radio_channel".into());
    p
}

/// 一座远端终端：遥控放开没有。
pub fn radio_terminal_page(open: bool) -> SitePage {
    let mut p = page("radio_terminal");
    let state = if open {
        "radio_open"
    } else {
        "radio_read_only"
    };
    word(&mut p, "radio.remote", state);
    button(&mut p, "radio_open".into());
    p
}

/// 控制台看到的一座远端终端。
pub struct RadioStation {
    /// 链路结果。
    pub remote: Remote,
    /// 终端身边的机器。
    pub machines: MachineOverview,
    /// 雷达看到的地下空洞；链路带不动雷达时不查。
    pub cavity: Option<[Coord; 3]>,
    /// 终端身边的发电设备。
    pub power: StationView,
}

/// 控制台：逐座列出远端的读数；前 `buttons` 座里放开了遥控、链路带得动命令的给停开按钮。
pub fn radio_console_page(stations: &[RadioStation], buttons: usize) -> SitePage {
    let mut p = page("radio_console");
    if stations.is_empty() {
        word(&mut p, "radio.state", "radio_no_link");
    }
    for (i, s) in stations.iter().enumerate() {
        let n = i + 1;
        let pos = s.remote.at;
        row(&mut p, "radio.station", at([pos.x, pos.y, pos.z]));
        let carries = match s.remote.payload {
            Payload::Telemetry => "radio_telemetry",
            Payload::Command => "radio_command",
            Payload::Survey => "radio_survey",
        };
        word(&mut p, "radio.link", carries);
        if s.remote.stopped {
            word(&mut p, "radio.remote", "radio_stopped");
        }
        add_machine_rows(&mut p, &s.machines);
        // 发电设备沿用发电站控制台的行；那边“附近没有设备”的提示不搬过来。
        let power = super::station_page(&s.power).rows;
        p.rows
            .extend(power.into_iter().filter(|(k, _)| k != "station_state"));
        if let Some(cavity) = s.cavity {
            row(&mut p, "radio.cavity", at(cavity));
        }
        if n <= buttons && s.remote.open && s.remote.payload >= Payload::Command {
            button(&mut p, format!("radio_stop_{n}"));
        }
    }
    p
}
