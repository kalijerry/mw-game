//! 机器窗口内容的文字：准星信息行与联机窗口共用，状态与原因只在这里翻成中文。

use mw_factory_host::{
    GridHealth, MachineWindow, PowerClass, WindowState, COLD_SHORT, CROWDED_IDLE, NIGHT_IDLE,
    NO_HEAT_IDLE, NO_RECIPE_IDLE, NO_SEA_IDLE, NO_SURFACE_IDLE, NO_TIDE_IDLE, NO_WASTE_IDLE,
    PIPE_BRANCH_IDLE, PIPE_CROWDED_IDLE, PIPE_LOOP_IDLE, PIPE_OPEN_IDLE, SINK_EMPTY_IDLE,
    UNSTEADY_IDLE,
};

/// 停摆原因的文字，`reason` 是 [`MachineWindow::reason`] 的编码。
fn paused_text(reason: u8) -> String {
    let key = match reason {
        1 => "play.factory.wait.overvoltage",
        2 => "play.factory.wait.tier",
        3 => "play.factory.wait.no_supply",
        4 => "play.factory.wait.short",
        5 => "play.factory.wait.port_limit",
        6 => "play.factory.wait.overload",
        7 => "play.factory.wait.remote_full",
        8 => "play.factory.wait.terminal_full",
        9 => "play.factory.wait.drive_away",
        _ => "play.factory.wait.none",
    };
    crate::i18n::tr(key)
}

/// 电压不符：`spec` 是“最低:最高:现在接的”档位，写明要几档、接的几档。
fn voltage_text(reason: u8, spec: &str) -> Option<String> {
    let mut tiers = spec.split(':').map(|n| n.parse::<u8>().ok());
    let (min, max, have) = (tiers.next()??, tiers.next()??, tiers.next()??);
    let (key, need) = match reason {
        1 => ("play.factory.wait.overvoltage_need", max.to_string()),
        _ if min == 0 || min >= max => ("play.factory.wait.tier_need", max.to_string()),
        _ => ("play.factory.wait.tier_need", format!("{min}–{max}")),
    };
    let have = have.to_string();
    Some(crate::i18n::tr_args(
        key,
        &[("need", &need), ("have", &have)],
    ))
}

/// 闲置原因的文字。`item` 把物品键换成显示名。
fn idle_text(w: &MachineWindow, item: &dyn Fn(&str) -> String) -> String {
    let output = |key: &str, name: String| crate::i18n::tr_args(key, &[("name", &name)]);
    match w.reason {
        2 => crate::i18n::tr("play.factory.block.tier_low"),
        3 => missing_text(w, item),
        4 => output("play.factory.block.output_full", item(&w.reason_item)),
        5 => output("play.factory.block.fluid_full", fluid_text(&w.reason_item)),
        6 => crate::i18n::tr("play.factory.block.switched_off"),
        8 => crate::i18n::tr("play.factory.source.covered"),
        9 => crate::i18n::tr("play.factory.source.lull"),
        10 => crate::i18n::tr("play.factory.source.no_flow"),
        11 => crate::i18n::tr("play.factory.source.no_fuel"),
        12 => crate::i18n::tr("play.factory.source.unused"),
        13 => output(
            "play.factory.block.tank_occupied",
            fluid_text(&w.reason_item),
        ),
        14 => crate::i18n::tr("play.factory.plant.no_water"),
        15 => crate::i18n::tr("play.factory.plant.no_steam"),
        16 => crate::i18n::tr("play.factory.plant.no_rotor"),
        17 => crate::i18n::tr("play.factory.plant.steam_blocked"),
        18 => crate::i18n::tr("play.factory.plant.condensate_blocked"),
        19 => crate::i18n::tr("play.factory.plant.output_blocked"),
        20 => crate::i18n::tr("play.factory.plant.turned_off"),
        21 => crate::i18n::tr("play.factory.plant.no_coolant"),
        22 => crate::i18n::tr("play.factory.plant.standby"),
        23 => crate::i18n::tr("play.factory.rig.no_control"),
        24 => crate::i18n::tr("play.factory.rig.no_power"),
        25 => crate::i18n::tr("play.factory.rig.no_loader"),
        26 => crate::i18n::tr("play.factory.rig.off"),
        27 => missing_part_text(&w.reason_item, item),
        28 => output("play.factory.rig.no_stage", item(&w.reason_item)),
        29 => crate::i18n::tr("play.factory.block.forge_hatch"),
        49 => crate::i18n::tr("play.factory.block.station"),
        COLD_SHORT => cold_text(&w.reason_item, "play.factory.cold.stopped"),
        32 => crate::i18n::tr("play.factory.beam.dark"),
        33 => crate::i18n::tr("play.factory.beam.weak"),
        34 => crate::i18n::tr("play.factory.beam.scattered"),
        35 => crate::i18n::tr("play.factory.source.no_animal"),
        CROWDED_IDLE => crate::i18n::tr("play.factory.block.crowded"),
        UNSTEADY_IDLE => crate::i18n::tr("play.factory.block.unsteady"),
        NO_HEAT_IDLE => crate::i18n::tr("play.factory.source.no_heat"),
        SINK_EMPTY_IDLE => crate::i18n::tr("play.factory.block.sink_empty"),
        NO_SURFACE_IDLE => crate::i18n::tr("play.factory.block.no_surface"),
        NO_SEA_IDLE => crate::i18n::tr("play.factory.block.no_sea"),
        NIGHT_IDLE => crate::i18n::tr("play.factory.block.night"),
        NO_TIDE_IDLE => crate::i18n::tr("play.factory.source.no_tide"),
        NO_WASTE_IDLE => crate::i18n::tr("play.factory.source.no_waste"),
        PIPE_OPEN_IDLE => crate::i18n::tr("play.factory.pipe.open"),
        PIPE_CROWDED_IDLE => crate::i18n::tr("play.factory.pipe.crowded"),
        PIPE_BRANCH_IDLE => crate::i18n::tr("play.factory.pipe.branch"),
        PIPE_LOOP_IDLE => crate::i18n::tr("play.factory.pipe.loop"),
        _ => crate::i18n::tr("play.factory.block.no_recipe"),
    }
}

/// 缺冷量：`spec` 是“千分比:原因键”。
fn cold_text(spec: &str, key: &str) -> String {
    let (permille, cause) = spec.split_once(':').unwrap_or((spec, ""));
    let pct = (permille.parse::<u16>().unwrap_or(0) / 10).to_string();
    let why = crate::i18n::tr(&format!("play.factory.cold.{cause}"));
    crate::i18n::tr_args(key, &[("pct", &pct), ("why", &why)])
}

/// 缺部件：部件的名字和该装在哪。`spec` 是“方块名@x y z”。
fn missing_part_text(spec: &str, item: &dyn Fn(&str) -> String) -> String {
    let (block, at) = spec.split_once('@').unwrap_or((spec, ""));
    let args = [("name", &*item(block)), ("at", at)];
    crate::i18n::tr_args("play.factory.plant.missing_part", &args)
}

fn fluid_text(key: &str) -> String {
    crate::look_factory::fluid_name(key).unwrap_or_else(|| key.to_owned())
}

/// 缺料清单：每种写明现有量和一批需要的量。
fn missing_text(w: &MachineWindow, item: &dyn Fn(&str) -> String) -> String {
    let rows: Vec<String> = w
        .missing
        .iter()
        .map(|m| {
            let (name, key) = if m.fluid {
                (fluid_text(&m.key), "play.factory.missing.fluid")
            } else {
                (item(&m.key), "play.factory.missing.item")
            };
            let (have, need) = (m.have.to_string(), m.need.to_string());
            crate::i18n::tr_args(key, &[("name", &name), ("have", &have), ("need", &need)])
        })
        .collect();
    let list = rows.join(&crate::i18n::tr("play.factory.missing.separator"));
    crate::i18n::tr_args("play.factory.block.missing_input", &[("list", &list)])
}

/// 机器状态的一行字：运行中、暂停（原因）、空闲（原因）。
pub fn status_text(w: &MachineWindow, item: &dyn Fn(&str) -> String) -> String {
    if let Some(rows) = &w.outages {
        let n = rows.len().to_string();
        return crate::i18n::tr_args("play.factory.outage.title", &[("count", &n)]);
    }
    if let Some(p) = &w.pumped {
        if !p.formed {
            return crate::i18n::tr("play.factory.pumped.unformed");
        }
        let (now, max) = (p.stored_units.to_string(), p.max_units.to_string());
        return crate::i18n::tr_args(
            "play.factory.pumped.stored",
            &[("now", &now), ("max", &max)],
        );
    }
    if let Some(reading) = w.meter {
        let now = reading.power.to_string();
        return crate::i18n::tr_args("play.factory.meter", &[("now", &now)]);
    }
    if (w.state, w.reason) == (WindowState::Idle, 7) {
        return crate::i18n::tr("play.factory.reactor_unsheltered");
    }
    if (w.state, w.reason) == (WindowState::Idle, NO_RECIPE_IDLE) {
        return crate::i18n::tr("play.factory.idle_plain");
    }
    match w.state {
        WindowState::Running if w.reason == COLD_SHORT => {
            cold_text(&w.reason_item, "play.factory.cold.slowed")
        }
        WindowState::Running if w.reason == UNSTEADY_IDLE => {
            crate::i18n::tr("play.factory.drifting")
        }
        WindowState::Running if w.reason == mw_factory_host::OIL_SHORT => {
            let why = w.reason_item.split(',');
            let why = why.map(|id| crate::i18n::tr(&format!("play.factory.oil.{id}")));
            let why = why.collect::<Vec<_>>().join(" / ");
            crate::i18n::tr_args("play.factory.oil.short", &[("why", &why)])
        }
        WindowState::Running if w.reason == mw_factory_host::STEAM_EXTRACTING => {
            crate::i18n::tr_args("play.factory.steam_extracting", &[("ml", &w.reason_item)])
        }
        WindowState::Running => crate::i18n::tr("play.factory.running"),
        WindowState::Paused => {
            let volts = matches!(w.reason, 1 | 2)
                .then(|| voltage_text(w.reason, &w.reason_item))
                .flatten();
            let reason = volts.unwrap_or_else(|| paused_text(w.reason));
            crate::i18n::tr_args("play.factory.paused", &[("reason", &reason)])
        }
        WindowState::Idle => {
            let reason = idle_text(w, item);
            crate::i18n::tr_args("play.factory.idle", &[("reason", &reason)])
        }
    }
}

/// 最靠前批次的进度行；没有批次为 `None`。
pub fn progress_text(w: &MachineWindow) -> Option<String> {
    (w.progress.1 > 0).then(|| {
        let (cur, total) = (w.progress.0.to_string(), w.progress.1.to_string());
        crate::i18n::tr_args(
            "play.look.furnace.progress",
            &[("cur", &cur), ("total", &total)],
        )
    })
}

/// 蓄能站的水头、水量与往返效率；别的设备为空。
pub fn pumped_lines(w: &MachineWindow) -> Vec<String> {
    let Some(p) = &w.pumped else {
        return Vec::new();
    };
    let (head, water) = (p.head.to_string(), p.water.to_string());
    let percent = (p.round_trip_permille / 10).to_string();
    vec![
        crate::i18n::tr_args(
            "play.factory.pumped.water",
            &[("head", &head), ("water", &water)],
        ),
        crate::i18n::tr_args("play.factory.pumped.round_trip", &[("percent", &percent)]),
    ]
}

/// 断电记录仪的逐条文字，最新在前；没有记录时给一行说明，别的设备为空。
pub fn outage_lines(w: &MachineWindow) -> Vec<String> {
    let Some(rows) = &w.outages else {
        return Vec::new();
    };
    if rows.is_empty() {
        return vec![crate::i18n::tr("play.factory.outage.none")];
    }
    rows.iter()
        .map(|row| {
            let secs = row.age_ms / 1000;
            let (key, n) = match secs {
                0..=59 => ("play.factory.outage.seconds", secs),
                60..=3599 => ("play.factory.outage.minutes", secs / 60),
                _ => ("play.factory.outage.hours", secs / 3600),
            };
            let ago = crate::i18n::tr_args(key, &[("n", &n.to_string())]);
            let reason = crate::i18n::tr(if row.blackout {
                "play.factory.outage.blackout"
            } else {
                "play.factory.outage.paused"
            });
            let [x, y, z] = row.pos.map(|v| v.to_string());
            crate::i18n::tr_args(
                "play.factory.outage.row",
                &[
                    ("ago", &ago),
                    ("x", &x),
                    ("y", &y),
                    ("z", &z),
                    ("reason", &reason),
                ],
            )
        })
        .collect()
}

/// 计量表的时段累计，一段一行；别的设备为空。
pub fn meter_lines(w: &MachineWindow) -> Vec<String> {
    let Some(reading) = &w.meter else {
        return Vec::new();
    };
    let keys = [
        "play.factory.meter_total.s10",
        "play.factory.meter_total.m1",
        "play.factory.meter_total.m10",
        "play.factory.meter_total.h1",
    ];
    health_lines(reading.health)
        .into_iter()
        .chain(
            keys.into_iter()
                .zip(reading.totals)
                .map(|(key, n)| crate::i18n::tr_args(key, &[("total", &n.to_string())])),
        )
        .collect()
}

/// 车间频率，缺电时再写缺多少、哪一档受影响。
fn health_lines(health: GridHealth) -> Vec<String> {
    let hz = health.frequency();
    let hz = format!("{}.{:02}", hz / 100, hz % 100);
    let mut lines = vec![crate::i18n::tr_args(
        "play.factory.meter.frequency",
        &[("hz", &hz)],
    )];
    if let Some(class) = health.shed {
        let key = match class {
            PowerClass::Protected => "play.factory.meter.short.protected",
            PowerClass::Normal => "play.factory.meter.short.normal",
            PowerClass::Background => "play.factory.meter.short.background",
        };
        let args = [
            ("short", &*health.short.to_string()),
            ("demand", &*health.demand.to_string()),
        ];
        lines.push(crate::i18n::tr_args(key, &args));
    }
    lines
}
