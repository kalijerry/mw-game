//! 发电站控制台的页面：先说全厂出力，再列每种设备几台在转，停着的紧跟着写原因和位置。
//!
//! 数据由工厂宿主查出 [`StationView`] 交进来，单机与服务端用同一份。停堆按钮的键写明是哪一座、
//! 设成多少，客户端据此给那座堆芯发它自己的阀门设置，权限仍按那座堆芯所在的位置核对。

use super::{SiteAction, SitePage, SiteValue};
use mw_mod_powerplant::{Kind, Stall, StationView, CONSOLE_BLOCK, SCREEN_BLOCK};
use mw_runtime::Coord;

/// 停掉或恢复一座大堆芯的按钮键前缀，后接 `编号:x y z:设定`。
const VALVE: &str = "valve:";
/// 停掉或恢复一座小堆芯（裂变堆芯）的按钮键前缀，后接 `编号:x y z:设定`。
const CORE: &str = "core:";
/// 一起停下全部还开着的堆芯；客户端展开成逐座的设置。
pub const SCRAM_ALL: &str = "scram_all";

pub(super) fn is_block(block: &str) -> bool {
    block == CONSOLE_BLOCK || mw_world::glow::base_name(block) == SCREEN_BLOCK
}

fn slug(kind: Kind) -> &'static str {
    match kind {
        Kind::Incinerator => "incinerator",
        Kind::Turbine => "turbine",
        Kind::Fission => "fission",
        Kind::Enriched => "enriched",
        Kind::Plasma => "plasma",
        Kind::Fusion => "fusion",
        Kind::Pool => "pool",
        Kind::GrandTurbine => "grand_turbine",
        Kind::Basin => "basin",
        Kind::DryStore => "dry_store",
        Kind::BrickBoiler => "brick_boiler",
        Kind::FuelCell => "fuel_cell",
    }
}

pub(super) fn reason(why: Option<Stall>) -> &'static str {
    match why {
        Some(Stall::NoFuel) => "station_no_fuel",
        Some(Stall::NoWater) => "station_no_water",
        Some(Stall::NoSteam) => "station_no_steam",
        Some(Stall::NoRotor) => "station_no_rotor",
        Some(Stall::NoCoolant) => "station_no_coolant",
        Some(Stall::SteamBlocked) => "station_steam_blocked",
        Some(Stall::CondensateBlocked) => "station_condensate_blocked",
        Some(Stall::OutputBlocked) => "station_output_blocked",
        Some(Stall::TurnedOff) => "station_turned_off",
        Some(Stall::PowerUnused) => "station_unused",
        Some(Stall::MissingPart(_)) => "station_missing_part",
        None => "station_standby",
    }
}

/// 要人去现场处理的原因才写位置；关停、待机和没人用电不用跑一趟。
fn needs_a_visit(why: Option<Stall>) -> bool {
    !matches!(why, None | Some(Stall::TurnedOff | Stall::PowerUnused))
}

/// 控制台页面。
pub fn station_page(view: &StationView) -> SitePage {
    let mut rows = Vec::new();
    if view.kinds.is_empty() {
        let none = SiteValue::Key("station_none".into());
        rows.push(("station_state".into(), none));
    } else {
        let power = SiteValue::Text(view.power.to_string());
        rows.push(("station_power".into(), power));
    }
    for k in &view.kinds {
        let slug = slug(k.kind);
        let count = SiteValue::Text(format!("{} / {}", k.running, k.total));
        rows.push((format!("station.{slug}").into(), count));
        for &(why, n, at) in &k.idle {
            let key = format!("station_idle.{slug}.{n}").into();
            rows.push((key, SiteValue::Key(reason(why).into())));
            if needs_a_visit(why) {
                let label = if n == 1 {
                    "station_where"
                } else {
                    "station_one_at"
                };
                let at = SiteValue::Text(format!("{} {} {}", at.x, at.y, at.z));
                rows.push((label.into(), at));
            }
        }
    }
    let button = |key: String| SiteAction {
        key: key.into(),
        target: "".into(),
        op: "".into(),
        args: "".into(),
    };
    let mut actions = Vec::new();
    if view.reactors.iter().filter(|r| r.setting > 0).count() > 1 {
        actions.push(button(SCRAM_ALL.to_owned()));
    }
    for r in &view.reactors {
        let want = if r.setting > 0 { 0 } else { r.normal };
        let p = r.pos;
        let prefix = if r.small { CORE } else { VALVE };
        actions.push(button(format!(
            "{prefix}{}:{} {} {}:{want}",
            r.number, p.x, p.y, p.z
        )));
    }
    SitePage {
        kind: "station".into(),
        rows,
        actions,
    }
}

/// 解开大堆芯停堆按钮的键：编号、控制器坐标、要设成多少。
pub fn parse_station_valve(key: &str) -> Option<(u32, [Coord; 3], u64)> {
    parse_reactor(VALVE, key)
}

/// 解开小堆芯（裂变堆芯）停堆按钮的键：编号、控制器坐标、要设成多少。
pub fn parse_station_core(key: &str) -> Option<(u32, [Coord; 3], u64)> {
    parse_reactor(CORE, key)
}

fn parse_reactor(prefix: &str, key: &str) -> Option<(u32, [Coord; 3], u64)> {
    let mut parts = key.strip_prefix(prefix)?.split(':');
    let number = parts.next()?.parse().ok()?;
    let mut xyz = parts.next()?.split(' ').map(|v| v.parse().ok());
    let mut axis = || xyz.next()?;
    let pos = [axis()?, axis()?, axis()?];
    let want = parts.next()?.parse().ok()?;
    parts.next().is_none().then_some((number, pos, want))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_mod_powerplant::{StationKind, StationReactor};
    use mw_world::BlockPos;

    fn reactor(number: u32, x: Coord, setting: u64) -> StationReactor {
        StationReactor {
            number,
            pos: BlockPos::new(x, 64, -200),
            setting,
            normal: 32_000,
            small: false,
        }
    }

    fn small_reactor(number: u32, x: Coord, setting: u64) -> StationReactor {
        StationReactor {
            number,
            pos: BlockPos::new(x, 64, -200),
            setting,
            normal: 1,
            small: true,
        }
    }

    fn keys(page: &SitePage) -> Vec<&str> {
        page.actions.iter().map(|a| a.key.as_ref()).collect()
    }

    #[test]
    fn it_lists_what_runs_and_why_the_rest_stands_still() {
        let at = BlockPos::new(4, 65, -7);
        let page = station_page(&StationView {
            power: 13_900,
            kinds: vec![StationKind {
                kind: Kind::Turbine,
                total: 8,
                running: 5,
                idle: vec![
                    (Some(Stall::NoSteam), 2, at),
                    (Some(Stall::PowerUnused), 1, at),
                ],
            }],
            reactors: Vec::new(),
        });
        let text = |t: &str| SiteValue::Text(t.to_owned());
        let key = |k: &'static str| SiteValue::Key(k.into());
        assert_eq!(
            page.rows,
            vec![
                ("station_power".into(), text("13900")),
                ("station.turbine".into(), text("5 / 8")),
                ("station_idle.turbine.2".into(), key("station_no_steam")),
                ("station_one_at".into(), text("4 65 -7")),
                ("station_idle.turbine.1".into(), key("station_unused")),
            ]
        );
        assert!(page.actions.is_empty());
    }

    #[test]
    fn each_reactor_gets_its_own_button_and_two_running_ones_share_a_big_one() {
        let mut view = StationView {
            reactors: vec![reactor(1, -36, 32_000), reactor(2, 36, 8_000)],
            ..StationView::default()
        };
        assert_eq!(
            keys(&station_page(&view)),
            ["scram_all", "valve:1:-36 64 -200:0", "valve:2:36 64 -200:0"]
        );
        view.reactors[0].setting = 0;
        let page = station_page(&view);
        assert_eq!(
            keys(&page),
            ["valve:1:-36 64 -200:32000", "valve:2:36 64 -200:0"]
        );
        assert_eq!(
            parse_station_valve(&page.actions[0].key),
            Some((1, [-36, 64, -200], 32_000))
        );
    }

    #[test]
    fn small_cores_get_their_own_keys_and_share_scram_all() {
        let mut view = StationView {
            reactors: vec![reactor(1, -36, 32_000), small_reactor(2, 12, 1)],
            ..StationView::default()
        };
        assert_eq!(
            keys(&station_page(&view)),
            ["scram_all", "valve:1:-36 64 -200:0", "core:2:12 64 -200:0"]
        );
        assert_eq!(parse_station_valve("core:2:12 64 -200:0"), None);
        assert_eq!(
            parse_station_core("core:2:12 64 -200:0"),
            Some((2, [12, 64, -200], 0))
        );
        view.reactors[1].setting = 0;
        let page = station_page(&view);
        assert_eq!(
            keys(&page),
            ["valve:1:-36 64 -200:0", "core:2:12 64 -200:1"]
        );
        assert_eq!(
            parse_station_core(&page.actions[1].key),
            Some((2, [12, 64, -200], 1))
        );
    }

    #[test]
    fn a_malformed_button_does_nothing() {
        for key in [
            "valve:",
            "core:",
            "valve:1:1 2:0",
            "core:1:1 2:0",
            "valve:1:1 2 3:0:9",
            "take:1:1 2 3:0",
            "scram_all",
        ] {
            assert_eq!(parse_station_valve(key), None, "{key}");
            assert_eq!(parse_station_core(key), None, "{key}");
        }
    }
}
