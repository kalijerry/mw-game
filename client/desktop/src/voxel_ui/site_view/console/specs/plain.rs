//! 没有专门版面、但按钮铺得太满的页面：收成格子和多列按钮。

use super::Spec;

const fn page(state: bool) -> Spec {
    Spec {
        state,
        stored: &[],
        right: "",
        progress: false,
        choices: &[],
        steppers: &[],
        gauges: &[],
    }
}

/// 没登记版面、但存入按钮很多的页面。
pub(in super::super) const PLAIN: Spec = page(false);

/// 按钮很多但第一行是状态的页面。
pub(super) const PRESS: Spec = page(true);
