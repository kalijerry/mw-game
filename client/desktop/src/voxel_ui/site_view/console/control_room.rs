//! 控制室页面：每条回路一行“开 / 停”指示，放不下的进读数页。

use super::specs::Spec;
use mw_play::{SitePage, SiteValue};
use mw_ui::i18n::tr;
use mw_ui::site_screen::{ChoiceOption, ChoiceRow};

pub(super) const SPEC: Spec = Spec {
    state: true,
    stored: &[],
    right: "cr_count",
    progress: false,
    choices: &[],
    steppers: &[],
    gauges: &[],
};

/// 主页最多画几条回路；版面没有滚动。
const SHOWN: usize = 6;

/// 主页的回路行，和放进读数页的（名字、开停）。
pub(super) fn loops(page: &SitePage) -> (Vec<ChoiceRow>, Vec<(String, String)>) {
    let mut rows = Vec::new();
    let mut rest = Vec::new();
    for (key, value) in &page.rows {
        let SiteValue::Text(value) = value else {
            continue;
        };
        let mut parts = value.split('.');
        let (Some(process), Some(effect), Some(on)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        if key != "cr_loop" {
            continue;
        }
        let running = on == "1";
        let caption = format!(
            "{} · {}",
            tr(&format!("ui.regulator.process.{process}")),
            tr(&format!("ui.site.value.cr_{effect}")),
        );
        let option = |on: bool| ChoiceOption {
            label: tr(if on {
                "ui.site.value.cr_on"
            } else {
                "ui.site.value.cr_off"
            }),
            selected: running == on,
            action: None,
            item: None,
        };
        if rows.len() < SHOWN {
            rows.push(ChoiceRow {
                caption,
                options: vec![option(true), option(false)],
            });
        } else {
            rest.push((caption, option(running).label));
        }
    }
    (rows, rest)
}
