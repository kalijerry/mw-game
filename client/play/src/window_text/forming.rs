//! 成型车间换模原因与等待预览的本地化文字。

use mw_factory_host::{MachineWindow, FORMING_CHANGING, FORMING_DRAINING, FORMING_MISSING_MOLD};

pub(super) fn status(w: &MachineWindow, item: &dyn Fn(&str) -> String) -> Option<String> {
    let key = match w.reason {
        FORMING_MISSING_MOLD => {
            let name = item(&w.reason_item);
            return Some(crate::i18n::tr_args(
                "play.forming.missing",
                &[("name", &name)],
            ));
        }
        FORMING_DRAINING => "play.forming.draining",
        FORMING_CHANGING => "play.forming.changing",
        _ => return None,
    };
    Some(crate::i18n::tr_args(key, &[("ms", &w.reason_item)]))
}
