//! 本机房主的权限和开放范围。

use mw_network::authority::{AuthorityGrants, DEFAULT_VIEW, OWNER};
use mw_stream::StreamConfig;

/// 认定房主；画面要得比默认开放范围远时跟着放开（服务端另有上限 [`crate::MAX_OWNER_VIEW`]），小视距照旧用默认。
pub(super) fn set_host(grants: &AuthorityGrants, cheats: bool, view: &StreamConfig) {
    grants.set_host(OWNER, cheats);
    let [h, v] = DEFAULT_VIEW;
    grants.set_owner_view([
        view.radius_h.clamp(i32::from(h), 255) as u8,
        view.radius_v.clamp(i32::from(v), 255) as u8,
    ]);
}
