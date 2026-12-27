//! 站点页状态行的色块归类。

use mw_play::SiteValue;
use mw_ui::machine::Tone;

/// 状态词决定行首色块；数字和清单不标。
pub(super) fn tone(value: &SiteValue) -> Tone {
    let SiteValue::Key(key) = value else {
        return Tone::Quiet;
    };
    match key.as_ref() {
        "stalled"
        | "placed_bad"
        | "plant_open"
        | "plant_conditions"
        | "plant_door"
        | "plant_power"
        | "plant_empty"
        | "piece_stopped"
        | "piece_off"
        | "plant_off_lane"
        | "piece_no_control"
        | "piece_no_power"
        | "piece_no_loader"
        | "piece_no_furnace"
        | "piece_no_cooler"
        | "piece_no_pump"
        | "plant_shared"
        | "plant_output"
        | "station_steam_blocked"
        | "station_condensate_blocked"
        | "station_output_blocked"
        | "dock_no_partner"
        | "dock_route_taken"
        | "dock_no_crane"
        | "dock_no_water"
        | "dock_yard_full"
        | "launch_no_tower"
        | "launch_no_dock"
        | "launch_no_desk"
        | "launch_no_pad"
        | "launch_bay_full"
        | "bay_no_crane"
        | "bay_no_rack"
        | "bay_full"
        | "tether_no_segment"
        | "gravity_halted"
        | "gravity_field_lost"
        | "gravity_power_lost"
        | "gravity_output_full"
        | "gravity_field_weak"
        | "works_no_power"
        | "works_spare" => Tone::Blocked,
        "launch_roll" | "launch_fuel" | "launch_count" | "launch_climb" | "launch_landing"
        | "warp_checking" | "warp_trial" | "warp_charging" | "busy" | "running" | "placed_ok"
        | "research_ready" => Tone::Running,
        "launch_no_rocket"
        | "launch_no_fuel"
        | "launch_held"
        | "zone_none"
        | "piece_waiting"
        | "piece_lone"
        | "piece_idle"
        | "plant_checking"
        | "plant_dirty"
        | "plant_input"
        | "dock_no_route"
        | "station_no_fuel"
        | "station_no_water"
        | "station_no_steam"
        | "station_no_rotor"
        | "station_no_coolant"
        | "gravity_ring"
        | "gravity_items"
        | "gravity_power"
        | "gravity_venting"
        | "works_no_floor"
        | "works_no_maker"
        | "works_short"
        | "warp_missing_segments"
        | "warp_missing_fuel"
        | "warp_power_tier"
        | "warp_unpowered" => Tone::Waiting,
        _ => Tone::Quiet,
    }
}
