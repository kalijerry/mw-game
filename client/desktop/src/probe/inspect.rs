//! 把当前 F3+I 钉住对象的权威检查快照（含改动来源）附进 `mw-diag/1` 文本。

use mw_net::optrace::history::{append_sections, InspectSnapshot};
use mw_net::optrace::text::Report;
use std::sync::{Mutex, PoisonError};

static PINNED: Mutex<Option<InspectSnapshot>> = Mutex::new(None);

/// 更新当前钉住的检查快照；取消钉住时传 `None`。
pub fn set_inspect(snapshot: Option<InspectSnapshot>) {
    *PINNED.lock().unwrap_or_else(PoisonError::into_inner) = snapshot;
}

/// 若有已缓存的钉住快照，追加 `== inspect ==` 与 `== history ==` 分节。
pub(super) fn append_diag(report: &mut Report) {
    let guard = PINNED.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(snap) = guard.as_ref() {
        append_sections(snap, &[], report);
    }
}
