//! 绑定在已验 [`PlayerId`] 上的运行期身份与访问策略（显示名、管理员、封禁、踢出、白名单）。
//!
//! 显示名仅用于展示，**绝不参与任何鉴权判断**。

use anyhow::{bail, ensure, Result};
use mw_session::PlayerId;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard};

/// 玩家显示名允许的最大 UTF-8 字节长度。
pub const MAX_DISPLAY_NAME_BYTES: usize = 64;

/// 校验玩家显示名：须为非空、无空白或控制字符且不超过 [`MAX_DISPLAY_NAME_BYTES`] 的 UTF-8。
pub fn validate_display_name(raw: &str) -> Result<String> {
    let name = raw.trim();
    ensure!(
        !name.is_empty() && name.len() <= MAX_DISPLAY_NAME_BYTES,
        "display name length out of range"
    );
    ensure!(
        !name.bytes().any(|b| b <= 0x20 || b == 0x7f),
        "display name contains whitespace or control characters"
    );
    Ok(name.to_owned())
}

#[derive(Clone, Debug, Default)]
struct Inner {
    display_names: BTreeMap<PlayerId, String>,
    admins: BTreeSet<PlayerId>,
    banned: BTreeSet<PlayerId>,
    kicked: BTreeSet<PlayerId>,
    whitelist_enabled: bool,
    whitelist: BTreeSet<PlayerId>,
}

/// 跨网络线程、模拟线程与场景同步服务共享的实时访问策略句柄。
#[derive(Clone, Debug, Default)]
pub(crate) struct SharedPolicy(Arc<RwLock<Inner>>);

impl SharedPolicy {
    fn read(&self) -> RwLockReadGuard<'_, Inner> {
        self.0.read().unwrap_or_else(|e| e.into_inner())
    }

    fn write(&self) -> RwLockWriteGuard<'_, Inner> {
        self.0.write().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn set_display_name(&self, player: PlayerId, name: &str) -> Result<()> {
        let valid = validate_display_name(name)?;
        self.write().display_names.insert(player, valid);
        Ok(())
    }

    pub(crate) fn display_name(&self, player: PlayerId) -> Option<String> {
        self.read().display_names.get(&player).cloned()
    }

    pub(crate) fn set_admin(&self, player: PlayerId, is_admin: bool) {
        let mut st = self.write();
        if is_admin {
            st.admins.insert(player);
        } else {
            st.admins.remove(&player);
        }
    }

    pub(crate) fn is_admin(&self, player: PlayerId) -> bool {
        self.read().admins.contains(&player)
    }

    pub(crate) fn kick(&self, player: PlayerId) {
        self.write().kicked.insert(player);
    }

    pub(crate) fn clear_kick(&self, player: PlayerId) {
        self.write().kicked.remove(&player);
    }

    pub(crate) fn is_kicked(&self, player: PlayerId) -> bool {
        self.read().kicked.contains(&player)
    }

    pub(crate) fn ban(&self, player: PlayerId) {
        let mut st = self.write();
        st.banned.insert(player);
        st.kicked.insert(player);
    }

    pub(crate) fn unban(&self, player: PlayerId) {
        let mut st = self.write();
        st.banned.remove(&player);
        st.kicked.remove(&player);
    }

    pub(crate) fn is_banned(&self, player: PlayerId) -> bool {
        self.read().banned.contains(&player)
    }

    pub(crate) fn set_whitelist_enabled(&self, enabled: bool) {
        self.write().whitelist_enabled = enabled;
    }

    pub(crate) fn whitelist_enabled(&self) -> bool {
        self.read().whitelist_enabled
    }

    pub(crate) fn whitelist_add(&self, player: PlayerId) {
        self.write().whitelist.insert(player);
    }

    pub(crate) fn whitelist_remove(&self, player: PlayerId) {
        self.write().whitelist.remove(&player);
    }

    pub(crate) fn is_whitelisted(&self, player: PlayerId) -> bool {
        self.read().whitelist.contains(&player)
    }

    /// 检查玩家当前是否允许接入（未封禁、未被踢出，且满足白名单要求）。
    pub(crate) fn check_allowed(&self, player: PlayerId) -> Result<()> {
        let st = self.read();
        if st.banned.contains(&player) {
            bail!("player is banned");
        }
        if st.kicked.contains(&player) {
            bail!("player was kicked");
        }
        if st.whitelist_enabled && !st.whitelist.contains(&player) {
            bail!("player is not whitelisted");
        }
        Ok(())
    }
}
