//! The hand tools recognized by the extractor controller, shared by both hosts.

use mw_mod_structure::deposit_extractor_blueprint::CONTROLLER;

/// The existing craftable survey probe runs a complete composition scan.
pub const DEPOSIT_SURVEY_PROBE: &str = "survey_probe";

/// Whether a held item invokes surveying or focusing on this controller.
pub fn is_deposit_extractor_tool(block: &str, item: &str) -> bool {
    block == CONTROLLER
        && (item == DEPOSIT_SURVEY_PROBE
            || item.starts_with("ore_")
            || item.ends_with("_ore")
            || item.starts_with("clump_ore_")
            || matches!(item, "coal" | "quartz" | "deep_crystal"))
}
