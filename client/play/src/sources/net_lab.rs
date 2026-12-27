//! 谐工作台按实际工序列出模具与两路耗材。
use super::Book;
use mw_items::source::Way;
use mw_mod_magic::net_lab::{FEED, ROUTES};
pub(super) fn add(b: &mut Book) {
    for &(tool, raw, out) in ROUTES {
        b.add(
            out,
            Way::Interact,
            &["essence_workbench", tool, raw, FEED[0], FEED[1]],
            "essence_lab",
        );
    }
}
