//! 缆绳锚点的页面：建在哪种地方、缆放到第几段、通缆后能吊多少、几台爬升器在哪；停着时先说缺什么。
//! 按钮从背包往进货格里放料。

use super::super::{SiteAction, SitePage, SiteValue};
use mw_mod_tether::{
    Anchor, AnchorView, Down, Pod, Ride, Stall, DOCK_SECTIONS, MAX_CLIMBERS, MAX_STATIONS,
};

/// 锚点的方块名。
const ANCHOR: &str = "base:tether_anchor_t6";

pub(in super::super) fn is_block(block: &str) -> bool {
    mw_world::glow::base_name(block) == ANCHOR
}

/// 锚点页面。
pub fn tether_page(view: &AnchorView, inputs: &[(String, u32)]) -> SitePage {
    let state = match view.stall {
        Some(Stall::NoSegment) => "tether_no_segment",
        Some(Stall::Power) => "plant_power",
        Some(Stall::NoClimber) => "tether_no_climber",
        Some(Stall::NoPod) => "tether_no_pod",
        None => "running",
    };
    let site = match view.anchor {
        Anchor::Sea => "tether_sea",
        Anchor::Plain => "tether_plain",
        Anchor::Mountain => "tether_mountain",
    };
    let key = |k: &'static str| SiteValue::Key(k.into());
    let text = |s: String| SiteValue::Text(s);
    let mut rows = vec![
        ("tether_state".into(), key(state)),
        ("tether_site".into(), key(site)),
        (
            "tether_lowered".into(),
            text(format!("{} / {}", view.lowered, view.segments)),
        ),
    ];
    if view.capacity_kg > 0 {
        let tonnes = view.capacity_kg / 1_000;
        rows.push(("tether_capacity".into(), text(format!("{tonnes} t"))));
    }
    if view.capacity_kg > 0 {
        let climbers = format!("{} / {}", view.climbers, view.stations + 1);
        let stations = format!("{} / {MAX_STATIONS}", view.stations);
        rows.push(("tether_climbers".into(), text(climbers)));
        rows.push(("tether_stations".into(), text(stations)));
        let dock = format!("{} / {DOCK_SECTIONS}", view.dock);
        rows.push(("tether_dock".into(), text(dock)));
        let supply = if view.core {
            "tether_core_supply"
        } else {
            "tether_laser"
        };
        rows.push(("tether_supply".into(), key(supply)));
    }
    for ride in view.cars.iter().flatten() {
        let top = view.one_way_ms.max(1);
        let (way, gone) = if ride.ms < top {
            ("↑", ride.ms)
        } else {
            ("↓", top * 2 - ride.ms)
        };
        rows.push(("tether_cargo".into(), key(cargo(ride, ride.ms >= top))));
        let height = format!("{way} {}%", gone * 100 / top);
        rows.push(("tether_height".into(), text(height)));
    }
    SitePage {
        kind: "tether".into(),
        rows,
        actions: puts(view, inputs),
    }
}

/// 这班车上挂着什么。
fn cargo(ride: &Ride, coming_down: bool) -> &'static str {
    let goods = ride.back == Some(Down::Goods);
    if coming_down && ride.back.is_none() {
        return "tether_empty";
    }
    match ride.pod {
        Pod::Power => "tether_pod_power",
        Pod::Water => "tether_pod_water",
        Pod::Crystal if goods => "tether_down_crystal",
        Pod::Crystal => "tether_pod_crystal",
        Pod::Fiber if goods => "tether_down_fiber",
        Pod::Fiber => "tether_pod_fiber",
        Pod::Alloy if goods => "tether_down_alloy",
        Pod::Alloy => "tether_pod_alloy",
        Pod::Dock => "tether_pod_dock",
        Pod::Assembly if goods => "tether_down_girder",
        Pod::Assembly => "tether_pod_assembly",
        Pod::Probe if goods => "tether_down_dust",
        Pod::Probe => "tether_pod_probe",
    }
}

/// 现在装得上的东西各给一个投料按钮。
fn puts(view: &AnchorView, inputs: &[(String, u32)]) -> Vec<SiteAction> {
    let put = |item: &str, n: u32| SiteAction {
        key: format!("put:{item}:{n}").into(),
        target: "".into(),
        op: "".into(),
        args: String::new().into(),
    };
    if view.lowered < view.segments {
        // 进货格里等着放的缆段不用再投一遍。
        let waiting = inputs.iter().filter(|(k, _)| k == "tether_segment");
        let waiting: u32 = waiting.map(|(_, n)| n).sum();
        let left = (view.segments - view.lowered).saturating_sub(waiting);
        return match left {
            0 => Vec::new(),
            1 => vec![put("tether_segment", 1)],
            _ => vec![put("tether_segment", 1), put("tether_segment", left)],
        };
    }
    let mut out = Vec::new();
    if usize::from(view.climbers) < MAX_CLIMBERS && view.climbers <= view.stations {
        out.push(put("tether_climber", 1));
    }
    if view.stations < MAX_STATIONS {
        out.push(put("tether_station", 1));
    }
    if !view.core {
        out.push(put("tether_core", 1));
    }
    for pod in ["power", "water", "crystal", "fiber", "alloy"] {
        out.push(put(&format!("tether_pod_{pod}"), 1));
    }
    let built = view.dock >= DOCK_SECTIONS;
    if !built {
        out.push(put("tether_pod_dock", 1));
    }
    if built && view.core {
        out.push(put("tether_pod_assembly", 1));
    }
    if built {
        out.push(put("tether_pod_probe", 1));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segments_already_waiting_are_not_asked_for_again() {
        let view = AnchorView {
            anchor: Anchor::Plain,
            segments: 38,
            lowered: 4,
            progress_ms: 0,
            capacity_kg: 0,
            climbers: 0,
            stations: 0,
            core: false,
            dock: 0,
            cars: Default::default(),
            one_way_ms: 0,
            stall: None,
        };
        let keys = |inputs: &[(String, u32)]| -> Vec<String> {
            let actions = puts(&view, inputs);
            actions.iter().map(|a| a.key.to_string()).collect()
        };
        let held = |n| [("tether_segment".to_string(), n)];
        assert_eq!(keys(&[]), ["put:tether_segment:1", "put:tether_segment:34"]);
        assert_eq!(keys(&held(30))[1], "put:tether_segment:4");
        assert!(keys(&held(34)).is_empty());
    }
}
