//! 领地视图与联机领地命令的排队（`/team`、`/claim`、`/unclaim`）。命令与领地都由服务端执行和下发，
//! 这里只保留排队与供大地图和本机网页控制台显示的视图缓存。

use super::map_claims::ClaimsView;
use super::Overlay;

/// 联机领地命令排队与领地视图缓存。
#[derive(Default)]
pub(super) struct ClaimsEntry {
    remote_pending: Vec<String>,
    view: ClaimsView,
}

/// 判断一行输入是否为领地命令（`/claim`、`/unclaim`、`/team`）。
pub(super) fn is_claim_line(line: &str) -> bool {
    let head = line
        .trim()
        .strip_prefix('/')
        .unwrap_or("")
        .split_ascii_whitespace()
        .next()
        .unwrap_or("");
    matches!(
        head.to_ascii_lowercase().as_str(),
        "claim" | "unclaim" | "team"
    )
}

impl ClaimsEntry {
    pub(super) fn view(&self) -> &ClaimsView {
        &self.view
    }
    #[cfg(test)]
    pub(super) fn set_view_for_test(&mut self, view: ClaimsView) {
        self.view = view;
    }
    pub(super) fn queue_remote(&mut self, line: String) {
        self.remote_pending.push(line);
    }
    pub(super) fn take_remote(&mut self) -> Vec<String> {
        std::mem::take(&mut self.remote_pending)
    }
}

impl Overlay {
    /// 取走聊天下单的联机领地命令（`/team`、`/claim`、`/unclaim`）。
    pub fn take_remote_claims(&mut self) -> Vec<String> {
        self.claims.take_remote()
    }

    /// 领地视图。远程局的领地由服务端下发，本机没有可读的存档，视图保持为空。
    pub(super) fn refresh_claims(&mut self) {
        #[cfg(feature = "claims")]
        {
            let view = ClaimsView::default();
            if let Some(web) = &self.web {
                web.set_claims(view.rects.clone());
            }
            self.claims.view = view;
        }
    }
}
