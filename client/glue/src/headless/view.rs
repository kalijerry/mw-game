//! 画面要多远，服务端就开放多远。

use mw_network::authority::{AuthorityGrants, DEFAULT_VIEW};
use mw_stream::StreamConfig;

/// 画面要得比默认开放范围远时跟着放开（服务端另有上限 [`crate::MAX_VIEW`]），小视距照旧用默认。
pub(super) fn widen(grants: &AuthorityGrants, view: &StreamConfig) {
    let [h, v] = DEFAULT_VIEW;
    grants.set_view_radius([
        view.radius_h.clamp(i32::from(h), 255) as u8,
        view.radius_v.clamp(i32::from(v), 255) as u8,
    ]);
}
