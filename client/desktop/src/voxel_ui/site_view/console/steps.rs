//! 加减一个数的按钮排成一行：减的在左，当前值居中，加的在右。

use super::raw;
use super::specs::Stepper;
use mw_play::{SiteAction, SitePage};
use mw_ui::i18n::tr;
use mw_ui::site_screen::{ChoiceOption, ChoiceRow};

pub(super) fn owns(s: &Stepper, key: &str) -> bool {
    key.strip_prefix(s.prefix)
        .is_some_and(|n| n.parse::<u32>().is_ok())
}

fn show(n: u32) -> String {
    if n == 0 {
        tr("ui.site.console.off")
    } else {
        n.to_string()
    }
}

/// 页面上没有这种按钮时不画这一行。
pub(super) fn row(page: &SitePage, actions: &[SiteAction], s: &Stepper) -> Option<ChoiceRow> {
    let now: u32 = raw(page, s.row).and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut steps: Vec<(u32, usize)> = actions
        .iter()
        .enumerate()
        .filter_map(|(i, a)| Some((a.key.strip_prefix(s.prefix)?.parse().ok()?, i)))
        .collect();
    if steps.is_empty() {
        return None;
    }
    steps.sort_unstable();
    let option = |&(n, i): &(u32, usize)| ChoiceOption {
        // 归零不是“减若干”，单独写“关”。
        label: if n == 0 {
            show(0)
        } else {
            format!("{:+}", i64::from(n) - i64::from(now))
        },
        selected: false,
        action: Some(i),
        item: None,
    };
    let mut options: Vec<_> = steps.iter().filter(|x| x.0 < now).map(option).collect();
    options.push(ChoiceOption {
        label: show(now),
        selected: true,
        action: None,
        item: None,
    });
    options.extend(steps.iter().filter(|x| x.0 > now).map(option));
    Some(ChoiceRow {
        caption: tr(s.caption),
        options,
    })
}
