//! 按工位档位匹配电缆、变压器与发电机物品键。

/// 从工位名解析档位（如 `crusher_t3` -> `3`，`electrolyzer_t4` -> `4`，无后缀返回 `1`）。
pub(crate) fn station_tier(name: &str) -> u8 {
    let key = crate::rigs::strip_ns(name);
    if let Some((_, suffix)) = key.rsplit_once("_t") {
        if !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit()) {
            if let Ok(t) = suffix.parse::<u8>() {
                return t;
            }
        }
    }
    1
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
