//! 货运车站的页面：线路号、发车间隔、对面车站、列车和装卸设备；停着时先说缺什么。
//!
//! 按钮键就是要发的设置文本（`rline:`、`rslot:`、`rwait:`、`rpri:`、`rtake:`、`rneed:` 加数字），客户端原样发给车站。

use super::{SiteAction, SitePage, SiteValue};
use mw_mod_rail::{Stall as RailStall, StationView, LOCOS, MAX_LINE, WAGONS};

/// 车站的方块名。
const STATION: &str = "base:rail_station";
/// 线路号和发车间隔按钮的键前缀，与工厂设置命令相同。
const LINE: &str = "rline:";
const SLOT: &str = "rslot:";
/// 可选的发车间隔，秒；0 是装满就走。
const SLOTS: [u16; 5] = [0, 30, 60, 120, 300];
/// 可选的缺货量，件；0 是有货就送。
const NEEDS: [u16; 4] = [0, 64, 256, 1024];
/// 装卸设备的物品键，顺序同车站视图里的台数。
const GEAR: [&str; 6] = [
    "rail_chute",
    "rail_tippler",
    "rail_arm",
    "rail_cold_dock",
    "rail_box_crane",
    "rail_gantry",
];

pub(super) fn is_block(block: &str) -> bool {
    mw_world::glow::base_name(block) == STATION
}

/// 原因的文案键，缺装卸设备时再带上是哪种车。
fn reason(why: RailStall) -> (&'static str, Option<usize>) {
    match why {
        RailStall::NoLine => ("rail_no_line", None),
        RailStall::NoTrack => ("rail_no_track", None),
        RailStall::NoPartner => ("rail_no_partner", None),
        RailStall::LineTaken => ("rail_line_taken", None),
        RailStall::NoTrain => ("rail_no_train", None),
        RailStall::NoPath => ("rail_no_path", None),
        RailStall::TooHeavy => ("rail_too_heavy", None),
        RailStall::NoFuel => ("rail_no_fuel", None),
        RailStall::NoWire => ("rail_no_wire", None),
        RailStall::NoPower => ("rail_no_power", None),
        RailStall::NoLoader(w) => ("rail_no_loader", Some(w as usize)),
        RailStall::NoUnloader(w) => ("rail_no_unloader", Some(w as usize)),
        RailStall::NoYard => ("rail_no_yard", None),
        RailStall::Signal => ("rail_signal", None),
        RailStall::OutputFull => ("rail_output_full", None),
    }
}

fn button(prefix: &str, n: u16) -> SiteAction {
    SiteAction {
        key: format!("{prefix}{n}").into(),
        target: "".into(),
        op: "".into(),
        args: "".into(),
    }
}

/// 换线路号（前后各一号、前后各十号、停用）、发车间隔、收哪种货和缺货量的按钮。
fn actions(view: &StationView) -> Vec<SiteAction> {
    let (line, slot, full, priority) = (view.line, view.slot, view.full, view.priority);
    let mut lines: Vec<u16> = [-10, -1, 1, 10]
        .into_iter()
        .filter_map(|step| line.checked_add_signed(step))
        .filter(|n| (1..=MAX_LINE).contains(n))
        .collect();
    if line > 0 {
        lines.push(0);
    }
    let slots = SLOTS.into_iter().filter(|&s| line > 0 && s != slot);
    let mut out: Vec<SiteAction> = lines.into_iter().map(|n| button(LINE, n)).collect();
    out.extend(slots.map(|s| button(SLOT, s)));
    if line > 0 {
        out.push(button("rwait:", u16::from(!full)));
        out.push(button("rpri:", u16::from(!priority)));
        let takes = (0..=WAGONS.len() as u16).filter(|&n| n != u16::from(view.takes));
        out.extend(takes.map(|n| button("rtake:", n)));
        let needs = NEEDS.into_iter().filter(|&n| n != view.need);
        out.extend(needs.map(|n| button("rneed:", n)));
    }
    out
}

/// 车站页面。带物品名的行，键是 `前缀:物品键`，客户端换成玩家看的名字。
pub fn rail_page(view: &StationView) -> SitePage {
    let text = SiteValue::Text;
    let (state, wagon) = view.stall.map_or(("running", None), reason);
    let mut rows = vec![("rail_state".into(), SiteValue::Key(state.into()))];
    let mut row = |k: String, v: SiteValue| rows.push((k.into(), v));
    if let Some(w) = wagon {
        row(format!("rail_wagon:{}", WAGONS[w]), text(String::new()));
    }
    if view.line > 0 {
        row("rail_line".into(), text(view.line.to_string()));
        let slot = match view.slot {
            0 => SiteValue::Key("rail_when_full".into()),
            s => text(s.to_string()),
        };
        row("rail_slot".into(), slot);
        // 这几行是多选一的当前值，客户端按它高亮。
        let key = |k: &str| SiteValue::Key(k.to_owned().into());
        let wait = if view.full {
            "rail_wait_full"
        } else {
            "rail_go_any"
        };
        row("rail_wait".into(), key(wait));
        let rank = if view.priority {
            "rail_priority"
        } else {
            "rail_normal"
        };
        row("rail_rank".into(), key(rank));
        row(
            "rail_take".into(),
            key(&format!("rail_kind_{}", view.takes)),
        );
        row("rail_need".into(), text(view.need.to_string()));
        if view.stops > 2 {
            row("rail_stops".into(), text((view.stops - 1).to_string()));
        }
        if view.streak > 0 {
            row("rail_streak".into(), text(view.streak.to_string()));
        }
    }
    if let Some(p) = view.partner {
        let at = format!("{} {} {}", p[0], p[1], p[2]);
        row("rail_partner".into(), text(at));
    }
    if let Some((loco, cars)) = &view.train {
        let place = match (view.running, view.here) {
            (true, _) => "rail_on_way",
            (false, true) => "rail_here",
            (false, false) => "rail_there",
        };
        row("rail_train".into(), SiteValue::Key(place.into()));
        let loco = LOCOS[*loco as usize];
        row(format!("rail_loco:{loco}"), text(String::new()));
        for &(wagon, loaded) in cars {
            let car = format!("rail_car:{}", WAGONS[wagon as usize]);
            row(car, text(loaded.to_string()));
        }
    }
    for (key, &count) in GEAR.iter().zip(&view.equipment) {
        if count > 0 {
            row(format!("rail_gear:{key}"), text(count.to_string()));
        }
    }
    SitePage {
        kind: "rail".into(),
        rows,
        actions: actions(view),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(line: u16, slot: u16) -> Vec<String> {
        let all = actions(&StationView {
            line,
            slot,
            full: false,
            priority: true,
            takes: 5,
            need: 64,
            stops: 2,
            streak: 0,
            partner: None,
            train: None,
            running: false,
            here: false,
            equipment: [0; 6],
            stall: None,
        });
        all.iter().map(|a| a.key.to_string()).collect()
    }

    #[test]
    fn buttons_stay_within_the_allowed_numbers() {
        assert_eq!(keys(0, 0), ["rline:1", "rline:10"]);
        assert_eq!(
            keys(1, 60),
            [
                "rline:2",
                "rline:11",
                "rline:0",
                "rslot:0",
                "rslot:30",
                "rslot:120",
                "rslot:300",
                "rwait:1",
                "rpri:0",
                "rtake:0",
                "rtake:1",
                "rtake:2",
                "rtake:3",
                "rtake:4",
                "rneed:0",
                "rneed:256",
                "rneed:1024"
            ]
        );
    }
}
