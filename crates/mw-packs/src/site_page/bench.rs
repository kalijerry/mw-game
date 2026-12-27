//! 厂房页面上的调参台：三个参数、试产结果和现用的工艺卡。

use super::{SiteAction, SitePage, SiteValue};
use mw_mod_plant::BenchView;
use mw_process_window::{Axis, Goal, Hint, CARD_SCORE};

fn hint(h: Hint) -> &'static str {
    match h {
        Hint::Raise(Axis::Temperature) => "proc_raise_temp",
        Hint::Lower(Axis::Temperature) => "proc_lower_temp",
        Hint::Raise(Axis::Takt) => "proc_raise_takt",
        Hint::Lower(Axis::Takt) => "proc_lower_takt",
        Hint::Raise(Axis::Feed) => "proc_raise_feed",
        Hint::Lower(Axis::Feed) => "proc_lower_feed",
    }
}

fn goal(g: Goal) -> &'static str {
    match g {
        Goal::Speed => "proc_speed",
        Goal::Material => "proc_material",
        Goal::Power => "proc_power",
    }
}

/// 把调参台接在厂房页面后面。
pub fn add_bench(page: &mut SitePage, view: &BenchView) {
    let mut row = |key: &'static str, value| page.rows.push((key.into(), value));
    let model = view.model.strip_prefix("base:").unwrap_or(&view.model);
    row("proc_machine", SiteValue::Item(model.into()));
    let [temp, takt, feed] = view.settings.0;
    row("proc_temp", SiteValue::Text(temp.to_string()));
    row("proc_takt", SiteValue::Text(takt.to_string()));
    row("proc_feed", SiteValue::Text(feed.to_string()));
    if view.waiting {
        row("proc_score", SiteValue::Key("proc_waiting".into()));
    }
    if let Some(trial) = view.trial {
        let score = format!("{} / 100", trial.score);
        row("proc_score", SiteValue::Text(score));
        if let Some(h) = trial.hint {
            row("proc_hint", SiteValue::Key(hint(h).into()));
        }
    }
    match (view.library, view.unlinked) {
        (false, _) => row("proc_link", SiteValue::Key("proc_no_library".into())),
        (true, 0) => row("proc_link", SiteValue::Key("proc_linked".into())),
        (true, n) => row("proc_unlinked", SiteValue::Text(n.to_string())),
    }
    match view.card {
        Some(card) => {
            row("proc_card", SiteValue::Key(goal(card.goal).into()));
            row("proc_card_score", SiteValue::Text(card.score.to_string()));
        }
        None => row("proc_card", SiteValue::Key("proc_no_card".into())),
    }
    let mut button = |key: &'static str| {
        page.actions.push(SiteAction {
            key: key.into(),
            target: "".into(),
            op: "".into(),
            args: "".into(),
        })
    };
    if view.kinds > 1 {
        button("proc_next");
    }
    for key in [
        "proc_temp_down",
        "proc_temp_up",
        "proc_takt_down",
        "proc_takt_up",
        "proc_feed_down",
        "proc_feed_up",
    ] {
        button(key);
    }
    if !view.waiting {
        button("proc_trial");
    }
    if view.trial.is_some_and(|t| t.score >= CARD_SCORE) {
        for key in ["proc_fix_speed", "proc_fix_material", "proc_fix_power"] {
            button(key);
        }
    }
}
