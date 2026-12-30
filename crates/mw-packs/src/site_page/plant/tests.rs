//! 厂房页面的测试。

use super::*;

fn view() -> HallView {
    HallView {
        terminal: BlockPos::new(0, 0, 0),
        trial: 0,
        before: None,
        after: None,
        checking: false,
        formed: true,
        gaps: Vec::new(),
        stall: None,
        waiting: Vec::new(),
        open_doors: 0,
        open_door_coords: Vec::new(),
        missing: Vec::new(),
        cleanliness: 97,
        filter_outage_ms: None,
        filter_ceiling: Some(100),
        required: 90,
        depth: 1,
        bottleneck: None,
        unready: None,
        devices: 4,
        busy: 3,
        demand: 12,
        losses: Vec::new(),
    }
}

fn row(page: &SitePage, key: &str) -> Option<SiteValue> {
    let mut rows = page.rows.iter();
    rows.find(|r| r.0 == key).map(|r| r.1.clone())
}

#[test]
fn a_leaking_hall_lists_its_gaps_through_the_wire() {
    let gaps: Vec<_> = (0..20).map(|x| BlockPos::new(x, -3, 7)).collect();
    let view = HallView {
        formed: false,
        stall: Some(Stall::Open),
        gaps: gaps.clone(),
        ..view()
    };
    let page = SitePage::decode(&plant_page(&view, Vec::new(), None, &[]).encode()).unwrap();
    assert_eq!(row(&page, "plant_gaps"), Some(SiteValue::Text("20".into())));
    let cells: Vec<_> = page
        .rows
        .iter()
        .filter_map(|(k, v)| gap_cell(k, v))
        .collect();
    assert_eq!(cells, gaps[..GAP_ROWS]);
    assert_eq!(row(&page, "plant_devices"), None);
}

#[test]
fn a_starved_hall_names_what_it_lacks() {
    let view = HallView {
        stall: Some(Stall::Input(mw_mod_plant::Res::Item(3))),
        ..view()
    };
    let page = plant_page(&view, vec![("rod_silicon".into(), false)], None, &[]);
    assert_eq!(page.rows[0].1, SiteValue::Key("plant_input".into()));
    assert_eq!(page.rows[1].1, SiteValue::Item("rod_silicon".into()));
    assert_eq!(
        row(&page, "plant_clean"),
        Some(SiteValue::Text("97% / 90%".into()))
    );
    assert_eq!(
        row(&page, "plant_air_check"),
        Some(SiteValue::Key("plant_air_ready".into()))
    );
}

#[test]
fn a_clean_hall_reports_air_leaks_from_open_doors_separately_from_shell_gaps() {
    let door = BlockPos::new(3_000_000_000, 5, -3_000_000_001);
    let mut hall = HallView {
        cleanliness: 70,
        open_doors: 1,
        open_door_coords: vec![door],
        stall: Some(Stall::DoorOpen),
        ..view()
    };
    let page = plant_page(&hall, Vec::new(), None, &[]);
    let page = SitePage::decode(&page.encode()).unwrap();
    assert_eq!(
        row(&page, "plant_air_check"),
        Some(SiteValue::Key("plant_air_close_doors".into()))
    );
    let (key, value) = page.rows.iter().find(|(key, _)| key == OPEN_DOOR).unwrap();
    assert_eq!(open_door_cell(key, value), Some(door));
    assert_eq!(gap_cell(key, value), None);

    hall.checking = true;
    let checking = plant_page(&hall, Vec::new(), None, &[]);
    assert_eq!(row(&checking, "plant_air_check"), None);
    assert_eq!(row(&checking, OPEN_DOOR), None);
}

#[test]
fn a_filter_outage_shows_game_seconds_in_the_air_check() {
    let mut hall = HallView {
        filter_outage_ms: Some(7_050),
        stall: Some(Stall::Power),
        ..view()
    };
    let page = plant_page(&hall, Vec::new(), None, &[]);
    let page = SitePage::decode(&page.encode()).unwrap();
    assert_eq!(
        row(&page, "plant_filter_outage"),
        Some(SiteValue::Text("7.05".into()))
    );
    hall.checking = true;
    let checking = plant_page(&hall, Vec::new(), None, &[]);
    assert_eq!(row(&checking, "plant_filter_outage"), None);
}

#[test]
fn a_nested_hall_compares_the_filter_ceiling_to_its_effective_requirement() {
    let hall = HallView {
        cleanliness: 95,
        filter_ceiling: Some(95),
        required: 97,
        stall: Some(Stall::Dirty),
        ..view()
    };
    let page = plant_page(&hall, Vec::new(), None, &[]);
    assert_eq!(
        row(&page, "plant_need_grade"),
        Some(SiteValue::Text("95% / 97%".into()))
    );
    assert_eq!(
        row(&page, "plant_air_check"),
        Some(SiteValue::Key("plant_air_improve_filter".into()))
    );
}

/// 别的工位还在做，整厂算在生产，但缺的那样照样写出来。
#[test]
fn a_running_hall_still_says_what_some_stations_wait_for() {
    let page = plant_page(&view(), vec![("paint_white".into(), false)], None, &[]);
    assert_eq!(page.rows[1].0, "plant_waiting");
    assert_eq!(page.rows[1].1, SiteValue::Item("paint_white".into()));
    assert_eq!(
        row(&plant_page(&view(), Vec::new(), None, &[]), "plant_waiting"),
        None
    );
}

#[test]
fn a_hall_with_many_shortages_names_the_last_one_too() {
    let short = (0..14).map(|n| (format!("part_{n}"), false)).collect();
    let page = plant_page(&view(), short, None, &[]);
    let last = SiteValue::Item("part_13".into());
    assert!(page.rows.iter().any(|r| r.1 == last));
}

#[test]
fn a_blocked_hall_names_what_is_stuck() {
    let view = HallView {
        stall: Some(Stall::Output(mw_mod_plant::Res::Fluid(3))),
        ..view()
    };
    let page = plant_page(&view, vec![("light_gas".into(), true)], None, &[]);
    assert_eq!(page.rows[0].1, SiteValue::Key("plant_output".into()));
    assert_eq!(page.rows[1].0, "plant_blocked");
    assert_eq!(page.rows[1].1, SiteValue::Fluid("light_gas".into()));
}

#[test]
fn a_station_without_its_part_is_named_while_the_rest_keeps_running() {
    let view = HallView {
        unready: Some(Module::Power),
        ..view()
    };
    let page = plant_page(&view, Vec::new(), None, &[]);
    let power = SiteValue::Key("piece_no_power".into());
    assert_eq!(row(&page, "plant_unready"), Some(power));
}
