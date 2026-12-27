use mw_plating::{plan, Fault, Part, Rack};

/// 前道三槽、`rinses` 级漂洗、可选封孔，行车放在 `hoists` 列出的槽位上。
fn line(rinses: i32, seal: bool, hoists: &[i32]) -> impl Fn(i32, bool) -> Option<Part> + '_ {
    move |step, above| {
        if above {
            return hoists.contains(&step).then_some(Part::Hoist);
        }
        match step {
            -3 => Some(Part::Degrease),
            -2 => Some(Part::Pickle),
            -1 => Some(Part::Rinse),
            s if s >= 1 && s <= rinses => Some(Part::Rinse),
            s if seal && s == rinses + 1 => Some(Part::Seal),
            _ => None,
        }
    }
}

fn rack(travel_ms: u64, water_permille: u32) -> Result<Rack, Fault> {
    Ok(Rack {
        travel_ms,
        water_permille,
    })
}

#[test]
fn more_rinses_save_water_and_lengthen_the_hoist_run() {
    assert_eq!(plan(false, line(1, false, &[0])), rack(10_000, 1000));
    assert_eq!(plan(false, line(3, false, &[0])), rack(14_000, 125));
    assert_eq!(plan(false, line(3, false, &[0, 1])), rack(7_000, 125));
    assert_eq!(plan(false, line(3, false, &[-3, 0, 1])), rack(7_000, 125));
}

#[test]
fn every_station_has_to_be_there_in_order() {
    assert_eq!(plan(false, |_, _| None), Err(Fault::Pretreatment));
    assert_eq!(plan(false, line(0, false, &[0])), Err(Fault::Rinse));
    assert_eq!(plan(true, line(2, false, &[0])), Err(Fault::Seal));
    assert_eq!(plan(true, line(2, true, &[0])), rack(14_000, 250));
    assert_eq!(plan(false, line(1, false, &[])), Err(Fault::Hoist));
}

#[test]
fn water_rounds_up() {
    let r = Rack {
        travel_ms: 0,
        water_permille: 125,
    };
    assert_eq!((r.water(8000), r.water(1)), (1000, 1));
}
