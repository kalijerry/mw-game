//! 谐质魔法与研究树页的 `SitePage` → `EssenceView` 映射。

use super::split_label_val;
use mw_play::{SiteAction, SitePage, SiteValue};
use mw_ui::i18n::tr;
use mw_ui::machine::Tone;
use mw_ui::site_screen::{
    essence_color, EssenceChip, EssenceView, ResearchNode, ResearchNodeState,
};

fn parse_essence_chips(text: &str) -> Vec<EssenceChip> {
    text.split(',')
        .filter_map(|part| {
            let (k, n) = part.trim().split_once(' ')?;
            let count = n.parse::<u32>().ok()?;
            Some(EssenceChip {
                label: tr(&format!("ui.site.essence.{k}")),
                count,
                color: essence_color(k),
            })
        })
        .collect()
}

pub(super) fn build(
    page: &SitePage,
    rows: &[String],
    tones: &[Tone],
    actions: &[SiteAction],
) -> EssenceView {
    let mut stats = Vec::new();
    let mut chips = Vec::new();
    let mut nodes = Vec::new();
    for (i, ((key, val), text)) in page.rows.iter().zip(rows).enumerate() {
        let tone = tones.get(i).copied().unwrap_or(Tone::Quiet);
        if key == "totals" {
            if let SiteValue::Text(t) = val {
                chips.extend(parse_essence_chips(t));
            }
            continue;
        }
        if let Some(id) = key.strip_prefix("research_state.") {
            let done = matches!(val, SiteValue::Key(k) if k == "research_done");
            let ready = matches!(val, SiteValue::Key(k) if k == "research_ready");
            let state = if done {
                ResearchNodeState::Unlocked
            } else if ready {
                ResearchNodeState::Ready
            } else {
                ResearchNodeState::Locked
            };
            let action_idx = ready
                .then(|| actions.iter().position(|a| a.key == format!("unlock:{id}")))
                .flatten();
            nodes.push(ResearchNode {
                label: tr(&format!("ui.site.research.{id}")),
                state,
                cost: Vec::new(),
                action_idx,
            });
            continue;
        }
        if let Some(id) = key.strip_prefix("research.") {
            let cost = match val {
                SiteValue::Text(t) => parse_essence_chips(t),
                _ => Vec::new(),
            };
            nodes.push(ResearchNode {
                label: tr(&format!("ui.site.research.{id}")),
                state: ResearchNodeState::Locked,
                cost,
                action_idx: None,
            });
            continue;
        }
        let (lbl, dv) = split_label_val(text);
        if key == "ir_job" || key == "ir_next" || key == "ir_done" {
            let state = match key.as_ref() {
                "ir_done" => ResearchNodeState::Unlocked,
                "ir_job" => ResearchNodeState::Ready,
                _ => ResearchNodeState::Locked,
            };
            if dv != tr("ui.site.value.empty") && !dv.is_empty() {
                nodes.push(ResearchNode {
                    label: format!("{lbl}: {dv}"),
                    state,
                    cost: Vec::new(),
                    action_idx: None,
                });
            }
            continue;
        }
        stats.push((lbl, if dv.is_empty() { "-".into() } else { dv }, tone));
    }
    EssenceView {
        stats,
        chips,
        nodes,
    }
}
