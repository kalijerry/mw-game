//! 苦卤的工序：沉镁、吹溴、吸附提锂，以及产物接到现有物品上。

use mw_saltworks::{adsorption, Order, ACID_PER_REGENERATION};
use serde_json::Value;

use super::recipe;

/// 苦卤：沉镁、吹溴、吸附提锂。
pub(super) fn recipes() -> Vec<Value> {
    let mut out = Vec::new();
    for (key, feed, into) in [
        ("settle_magnesium", "bittern", "demag_bittern"),
        ("settle_stripped", "li_free_bittern", "spent_bittern"),
    ] {
        out.push(recipe(
            key,
            "brine_reactor",
            (&[], &[(feed, 1_000), ("lime_milk", 500)]),
            (&[("magnesium_hydroxide", 4)], &[(into, 1_000)]),
            (8, true),
        ));
    }
    for (key, feed) in [
        ("strip_demag", "demag_bittern"),
        ("strip_spent", "spent_bittern"),
    ] {
        out.push(recipe(
            key,
            "bromine_stripper",
            (&[], &[(feed, 1_000), ("chlorine", 100)]),
            (&[], &[("tail_brine", 1_000), ("bromine", 100)]),
            (6, true),
        ));
    }
    for (order, feed, rest, loaded, key) in [
        (
            Order::LithiumFirst,
            "bittern",
            "li_free_bittern",
            "li_sorbent_fouled",
            "raw",
        ),
        (
            Order::MagnesiumFirst,
            "demag_bittern",
            "spent_bittern",
            "li_sorbent_loaded",
            "demag",
        ),
    ] {
        let got = adsorption(order);
        out.push(recipe(
            &format!("adsorb_{key}"),
            "lithium_column",
            (&[("li_sorbent", 1)], &[(feed, 1_000)]),
            (&[(loaded, 1)], &[(rest, 1_000)]),
            (10, true),
        ));
        let back = if got.needs_acid {
            "li_sorbent_spent"
        } else {
            "li_sorbent"
        };
        out.push(recipe(
            &format!("elute_{key}"),
            "lithium_column",
            (&[(loaded, 1)], &[("distilled_water", got.eluate_ml)]),
            (&[(back, 1)], &[("lithium_brine", got.eluate_ml)]),
            (6, true),
        ));
    }
    out.push(recipe(
        // 吸附柱不吃酸：酸再生回化工控制器做。
        "regenerate_sorbent",
        "chem_controller",
        (
            &[("li_sorbent_spent", 1)],
            &[("hydrochloric_acid", ACID_PER_REGENERATION)],
        ),
        (
            &[("li_sorbent", 1)],
            &[("waste_water", ACID_PER_REGENERATION)],
        ),
        (6, true),
    ));
    out.push(recipe(
        "chloride_from_hydroxide",
        "chem_controller",
        (&[("magnesium_hydroxide", 2)], &[("hydrochloric_acid", 500)]),
        (&[("magnesium_chloride", 2)], &[]),
        (8, true),
    ));
    out.push(recipe(
        "precipitate_lithium_salt",
        "chem_controller",
        (&[("soda_ash", 1)], &[("lithium_brine", 500)]),
        (&[("lithium_salt", 2)], &[]),
        (8, true),
    ));
    out.push(recipe(
        "brominate_retardant",
        "chem_controller",
        (&[("alumina", 1)], &[("bromine", 500)]),
        (&[("bromine_retardant", 4)], &[]),
        (8, true),
    ));
    out
}
