//! 按工位档位匹配电缆、变压器与发电机物品键。

use crate::know::{How, Way};
use mw_items::{ItemRegistry, Kind, RecipeRegistry};
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// 从工位名解析档位（如 `crusher_t3` -> `3`，`electrolyzer_t4` -> `4`，无后缀按机器数据，至少 `1`）。
pub(crate) fn station_tier(name: &str) -> u8 {
    let key = crate::rigs::strip_ns(name);
    // 机器档位是它最高能吃的电；电动筛分机用电小，一档线就带得动。
    if key == "sieve_t2" {
        return 1;
    }
    if let Some((_, suffix)) = key.rsplit_once("_t") {
        if !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit()) {
            if let Ok(t) = suffix.parse::<u8>() {
                return t;
            }
        }
    }
    // 名字里没档位的机器也可能是高档的（退火炉是三档），按机器数据认。
    book_tier(key).filter(|t| *t > 1).unwrap_or(1)
}

fn book_tier(key: &str) -> Option<u8> {
    static BOOK: OnceLock<Option<mw_items::StationBook>> = OnceLock::new();
    BOOK.get_or_init(|| mw_play::station_book().ok())
        .as_ref()?
        .tier(key)
}

/// 按工位档位返回匹配的电缆物品键（1 档使用默认 `cable`，其余使用 `cable_t0..=cable_t7`）。
pub(crate) fn cable_for_tier(tier: u8) -> &'static str {
    match tier {
        0 => "cable_t0",
        1 => "cable",
        2 => "cable_t2",
        3 => "cable_t3",
        4 => "cable_t4",
        5 => "cable_t5",
        6 => "cable_t6",
        _ => "cable_t7",
    }
}

/// 按工位档位返回匹配的变压器物品键；2 档及以下可由 `generator` / `generator_t2` 直供。
pub(crate) fn transformer_for_tier(tier: u8) -> Option<&'static str> {
    match tier {
        0..=2 => None,
        3 => Some("transformer_t3"),
        4 => Some("transformer_t4"),
        5 => Some("transformer_t5"),
        6 => Some("transformer_t6"),
        _ => Some("transformer_t7"),
    }
}

/// 按工位档位返回匹配的固体燃料发电机物品键（现有数据最高为 `generator_t2`）。
pub(crate) fn generator_for_tier(tier: u8) -> &'static str {
    if tier >= 2 {
        "generator_t2"
    } else {
        "generator"
    }
}

/// 按配方功率改挑机器档位。机器端口最多送本档额定功率（10×3^档），配方要得更多时
/// 低档机器永远停在“接口功率不足”，要换能带动它的最低一档。没有那一档的物品就不动。
pub(crate) fn lift_stations(
    items: &ItemRegistry,
    recipes: &RecipeRegistry,
    ways: &mut BTreeMap<String, Vec<Way>>,
) {
    let need: BTreeMap<&str, u64> = recipes
        .all()
        .iter()
        .filter_map(|r| match r.kind {
            Kind::Process {
                time_ms, energy, ..
            } if time_ms > 0 => Some((
                r.id.as_str(),
                (u64::from(energy) * 1000).div_ceil(u64::from(time_ms)),
            )),
            _ => None,
        })
        .collect();
    for way in ways.values_mut().flatten() {
        if let How::Machine(station, id) = &mut way.how {
            if let Some(higher) = need.get(id.as_str()).and_then(|p| lifted(station, *p)) {
                if items.id(&higher).is_some() {
                    *station = higher;
                }
            }
        }
    }
}

/// 带得动 `power` 的更高一档工位名；本档就够或七档也不够为 `None`。
fn lifted(station: &str, power: u64) -> Option<String> {
    let tier = station_tier(station);
    let base = station
        .rsplit_once("_t")
        .filter(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        .map_or(station, |(base, _)| base);
    let fit = (tier..=7).find(|t| power <= 10 * 3u64.pow(u32::from(*t)))?;
    (fit > tier).then(|| format!("{base}_t{fit}"))
}

/// 从机器旁往外接电的元件序列。变压器只连相邻两档，3 档及以上从 `generator_t2`
/// 起一档一台往上升：本档电缆、本档变压器、低一档电缆……直到二档电缆和发电机。
///
/// 五档以上的变压器还要配套柜和整件空地，这里只给出接线顺序。
pub(crate) fn wire_line_for(station: &str) -> Vec<&'static str> {
    let tier = station_tier(station);
    let mut line = Vec::new();
    for step in (3..=tier).rev() {
        line.push(cable_for_tier(step));
        line.extend(transformer_for_tier(step));
    }
    line.push(cable_for_tier(tier.min(2)));
    line.push(generator_for_tier(tier));
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifts_a_recipe_the_low_tier_port_cannot_feed() {
        assert_eq!(lifted("assembler", 30), None);
        assert_eq!(lifted("assembler", 40).as_deref(), Some("assembler_t2"));
        assert_eq!(lifted("electrolyzer_t3", 80), None);
        assert_eq!(
            lifted("foundry_controller_t3", 400).as_deref(),
            Some("foundry_controller_t4")
        );
    }

    #[test]
    fn resolves_tiered_cable_transformer_and_generator() {
        assert_eq!(station_tier("crusher"), 1);
        assert_eq!(station_tier("base:electrolyzer_t4"), 4);
        assert_eq!(station_tier("component_line_controller_t7"), 7);
        assert_eq!(cable_for_tier(0), "cable_t0");
        assert_eq!(cable_for_tier(1), "cable");
        assert_eq!(cable_for_tier(3), "cable_t3");
        assert_eq!(cable_for_tier(7), "cable_t7");
        assert_eq!(transformer_for_tier(1), None);
        assert_eq!(transformer_for_tier(2), None);
        assert_eq!(transformer_for_tier(3), Some("transformer_t3"));
        assert_eq!(transformer_for_tier(7), Some("transformer_t7"));
        assert_eq!(generator_for_tier(1), "generator");
        assert_eq!(generator_for_tier(2), "generator_t2");
        assert_eq!(generator_for_tier(5), "generator_t2");
        assert_eq!(wire_line_for("crusher"), vec!["cable", "generator"]);
        assert_eq!(wire_line_for("melter_t2"), vec!["cable_t2", "generator_t2"]);
        assert_eq!(
            wire_line_for("electrolyzer_t4"),
            vec![
                "cable_t4",
                "transformer_t4",
                "cable_t3",
                "transformer_t3",
                "cable_t2",
                "generator_t2"
            ]
        );
        assert_eq!(
            wire_line_for("electrolyzer_t3"),
            vec!["cable_t3", "transformer_t3", "cable_t2", "generator_t2"]
        );
    }
}
