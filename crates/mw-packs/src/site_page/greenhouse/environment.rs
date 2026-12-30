//! 站点页汇总各槽诊断，便于在温室操作时找到缺项。

use super::{text, SiteValue};
use mw_mod_farm::{GhCondition, GhSlotDiagnostic};
use std::borrow::Cow;
use std::collections::BTreeMap;

pub(super) fn add_rows(
    rows: &mut Vec<(Cow<'static, str>, SiteValue)>,
    diagnostics: &[GhSlotDiagnostic],
) {
    let total = diagnostics.len();
    let stalled = diagnostics.iter().filter(|slot| slot.stalled).count();
    let state = match (total, stalled) {
        (0, _) => "gh_empty",
        (_, 0) => "gh_growing",
        _ if stalled == total => "gh_all_stalled",
        _ => "gh_some_stalled",
    };
    rows.insert(0, ("gh_env_state".into(), SiteValue::Key(state.into())));
    if total == 0 {
        return;
    }

    let slots = |count: usize| text(format!("{count} / {total}"));
    let mut readouts = vec![("gh_env_stalled".into(), slots(stalled))];
    let mut conditions = BTreeMap::<GhCondition, usize>::new();
    let mut min_yield = u32::MAX;
    let mut max_yield = 0;
    let mut capped = 0;
    for slot in diagnostics {
        min_yield = min_yield.min(slot.yield_percent);
        max_yield = max_yield.max(slot.yield_percent);
        capped += usize::from(slot.capped);
        for &condition in &slot.conditions {
            *conditions.entry(condition).or_default() += 1;
        }
    }
    for (condition, count) in conditions {
        let key = match condition {
            GhCondition::Water => "gh_env_water",
            GhCondition::TempLow => "gh_env_temp_low",
            GhCondition::TempHigh => "gh_env_temp_high",
            GhCondition::HumidLow => "gh_env_humid_low",
            GhCondition::HumidHigh => "gh_env_humid_high",
            GhCondition::Nutrient => "gh_env_nutrient",
            GhCondition::Substrate => "gh_env_substrate",
            GhCondition::OutputSpace => "gh_env_output",
        };
        readouts.push((key.into(), slots(count)));
    }
    let yield_range = if min_yield == max_yield {
        format!("{min_yield}%")
    } else {
        format!("{min_yield}%–{max_yield}%")
    };
    readouts.push(("gh_env_yield".into(), text(yield_range)));
    if capped > 0 {
        readouts.push(("gh_env_cap".into(), slots(capped)));
    }
    drop(rows.splice(1..1, readouts));
}
