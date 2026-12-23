//! 农牧、温室与生物实验室的 `SitePage` → `BioView` 映射。

use super::{find_item, parse_pair_ratio, split_label_val};
use mw_items::ItemRegistry;
use mw_play::{SiteAction, SitePage, SiteValue};
use mw_ui::machine::Tone;
use mw_ui::site_screen::{BioCard, BioFactor, BioView};

pub(super) fn build(
    page: &SitePage,
    rows: &[String],
    tones: &[Tone],
    actions: &[SiteAction],
    items: &ItemRegistry,
) -> BioView {
    let mut factors = Vec::new();
    let mut cards = Vec::new();
    for (i, ((key, val), text)) in page.rows.iter().zip(rows).enumerate() {
        let tone = tones.get(i).copied().unwrap_or(Tone::Quiet);
        let (lbl, vtxt) = split_label_val(text);
        let is_factor = matches!(
            key.as_ref(),
            "farm_shift"
                | "farm_water_micro"
                | "farm_warm"
                | "farm_fertilizer"
                | "hive_climate"
                | "hive_ethanol"
        );
        if is_factor {
            let num = match val {
                SiteValue::Text(s) => s
                    .split(|c: char| !c.is_ascii_digit())
                    .find_map(|p| p.parse::<f32>().ok())
                    .unwrap_or(0.0),
                _ => 0.0,
            };
            let fluid = key.contains("water") || key.contains("ethanol") || key.contains("climate");
            let ratio = if num <= 1.0 {
                num.clamp(0.0, 1.0)
            } else {
                (num / 1000.0).clamp(0.12, 1.0)
            };
            factors.push(BioFactor {
                label: lbl,
                value_text: if vtxt.is_empty() { text.clone() } else { vtxt },
                ratio,
                fluid,
            });
            continue;
        }
        let progress = match val {
            SiteValue::Text(t) => parse_pair_ratio(t).map(|(r, _, _)| r),
            _ => None,
        };
        let (item, color) = match val {
            SiteValue::Item(k) => find_item(items, k),
            SiteValue::Key(k) => find_item(items, k),
            _ => (None, [90, 180, 118]),
        };
        cards.push(BioCard {
            item,
            color,
            label: lbl,
            value: if vtxt.is_empty() { "-".into() } else { vtxt },
            tone,
            progress,
        });
    }
    let control_count = actions
        .iter()
        .take_while(|a| !a.key.starts_with("put:") && !a.key.starts_with("take:"))
        .count();
    BioView {
        factors,
        cards,
        control_count,
    }
}
