//! 发电机与储能柜的准星信息行：出力、油箱、电量与充放电趋势。

use crate::game::VoxelGame;
use crate::look_extra::LookLine;
use crate::look_remote::Content;
use mw_factory_host::{CoolingCard, GridCard, LineCard, StorageCard, SwitchCard};
use mw_machine::Tie;
use mw_world::BlockPos;

/// 毫单位换成整单位。
fn units(milli: u64) -> String {
    (milli / 1000).to_string()
}

impl VoxelGame {
    /// 准星指着发电机或储能柜时的摘要行；其他方块和工厂未启用时返回空列表。
    pub(crate) fn factory_power_lines(&self, pos: BlockPos) -> Vec<LookLine> {
        if let Some(Content::Storage(s)) = self.looked_content(pos) {
            return storage_lines(*s);
        }
        if let Some(Content::Line(l)) = self.looked_content(pos) {
            return line_lines(*l);
        }
        if let Some(Content::Cooling(c)) = self.looked_content(pos) {
            return cooling_lines(*c);
        }
        if let Some(Content::Grid(g)) = self.looked_content(pos) {
            return grid_lines(*g);
        }
        if let Some(Content::Switch(s)) = self.looked_content(pos) {
            return switch_lines(*s);
        }
        let Some(factory) = self.dim.simulation.state().factory.as_ref() else {
            return Vec::new();
        };
        let industry = &factory.industry;
        if let Some(g) = industry.generator_status(pos) {
            let (out, max) = (g.output.to_string(), g.max_output.to_string());
            let mut rows = vec![LookLine::brief(crate::i18n::tr_args(
                "play.power.output",
                &[("out", &out), ("max", &max)],
            ))];
            if !g.free {
                rows.push(LookLine::detail(crate::i18n::tr_args(
                    "play.power.fuel",
                    &[("fuel", &units(g.fuel)), ("cap", &units(g.fuel_cap))],
                )));
            }
            return rows;
        }
        if let Some(l) = factory.line_card(pos) {
            return line_lines(l);
        }
        if let Some(c) = factory.cooling_card(pos) {
            return cooling_lines(c);
        }
        if let Some(s) = factory.switch_card(pos) {
            return switch_lines(s);
        }
        if let Some(g) = factory.grid_card(pos) {
            return grid_lines(g);
        }
        factory
            .storage_card(pos)
            .map_or_else(Vec::new, storage_lines)
    }
}

/// 开关合着还是断开。
fn switch_lines(s: SwitchCard) -> Vec<LookLine> {
    let key = match (s.open, s.breaker) {
        (true, true) => "play.switch.zone_open",
        (false, true) => "play.switch.zone_closed",
        (true, false) => "play.switch.open",
        (false, false) => "play.switch.closed",
    };
    let mut rows = vec![LookLine::brief(crate::i18n::tr(key))];
    let (key, seconds) = match s.tie {
        _ if !s.open => return rows,
        Tie::Free => return rows,
        Tie::Ready { seconds } => ("play.switch.sync_ready", seconds),
        Tie::Wait { seconds } => ("play.switch.sync_wait", seconds),
        Tie::TooFar => ("play.switch.sync_far", 0),
    };
    let seconds = seconds.to_string();
    let args = [("seconds", seconds.as_str())];
    rows.push(LookLine::brief(crate::i18n::tr_args(key, &args)));
    rows
}

/// 储能柜的电量与充放电两行。
fn storage_lines(s: StorageCard) -> Vec<LookLine> {
    let pct = (s.stored.saturating_mul(100) / s.capacity.max(1)).to_string();
    let (into, out) = (s.charge_rate.to_string(), s.discharge_rate.to_string());
    vec![
        LookLine::brief(crate::i18n::tr_args(
            "play.power.stored",
            &[
                ("stored", &units(s.stored)),
                ("cap", &units(s.capacity)),
                ("pct", &pct),
            ],
        )),
        LookLine::detail(crate::i18n::tr_args(
            "play.power.flow",
            &[("in", &into), ("out", &out)],
        )),
    ]
}

/// 长母线降容的说明。
fn line_lines(l: LineCard) -> Vec<LookLine> {
    let [length, now, rated] = [l.length, l.capacity, l.rated].map(|n| n.to_string());
    vec![LookLine::brief(crate::i18n::tr_args(
        "play.power.long_line",
        &[("length", &length), ("now", &now), ("rated", &rated)],
    ))]
}

/// 变流柜和逆变站带了多少；超带时说还剩几成效果、怎么办。
fn cooling_lines(c: CoolingCard) -> Vec<LookLine> {
    let [load, cap] = [c.load, c.capacity].map(|n| n.to_string());
    let key = if c.station {
        "play.power.station_load"
    } else {
        "play.power.cabinet_load"
    };
    let mut rows = vec![LookLine::brief(crate::i18n::tr_args(
        key,
        &[("load", &load), ("cap", &cap)],
    ))];
    if c.load > c.capacity {
        let pct = (c.capacity.saturating_mul(100) / c.load).to_string();
        rows.push(LookLine::brief(crate::i18n::tr_args(
            "play.power.too_hot",
            &[("pct", &pct)],
        )));
    }
    rows
}

/// 出线间隔：线路通没通、投运到几成、有没有第二回。
fn grid_lines(g: GridCard) -> Vec<LookLine> {
    const KEYS: [&str; 8] = [
        "play.grid.commissioning",
        "play.grid.no_gantry",
        "play.grid.no_switchgear",
        "play.grid.no_transformer",
        "play.grid.blocked",
        "play.grid.broken",
        "play.grid.no_far_bay",
        "play.grid.far_bay",
    ];
    let [x, y, z] = g.at.map(|v| v.to_string());
    let (length, towers) = (g.length.to_string(), g.towers.to_string());
    let key = match KEYS.get(usize::from(g.code)) {
        Some(_) if g.code == 0 && g.progress >= 1000 => "play.grid.live",
        Some(key) => key,
        None => return Vec::new(),
    };
    let pct = (g.progress / 10).to_string();
    let args = [
        ("x", x.as_str()),
        ("y", &y),
        ("z", &z),
        ("length", &length),
        ("towers", &towers),
        ("pct", &pct),
    ];
    let mut rows = vec![LookLine::brief(crate::i18n::tr_args(key, &args))];
    if g.code == 0 && g.progress >= 1000 {
        let ring = if g.ring {
            "play.grid.ring"
        } else {
            "play.grid.single"
        };
        rows.push(LookLine::detail(crate::i18n::tr_args(ring, &[])));
    }
    rows
}
