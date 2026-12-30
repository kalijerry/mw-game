//! 独立服务端社区运维纯底座规则模型。
//!
//! 覆盖状态探测脱敏公开摘要、进服行为准则版本确认、托管资源包 SHA-256 校验、
//! 自动备份轮转淘汰与单人配额治理判定。无网络、无墙钟、无真实文件系统 I/O。

mod admin;
mod admin_codec;
mod pack;
mod policy;

pub use admin::{
    authenticate_and_validate, AdminAction, AdminError, AdminRequest, AdminResponse,
    AdminResponseStatus, AdminToken, MAX_ADMIN_TOKEN_LEN, MAX_BACKUP_LABEL_BYTES,
    MAX_BROADCAST_BYTES, MAX_DETAIL_BYTES, MAX_PLAYER_ID_BYTES, MAX_REASON_BYTES,
    MIN_ADMIN_TOKEN_LEN,
};
pub use admin_codec::{
    decode_request, decode_response, encode_request, encode_response, ADMIN_CODEC_VERSION,
};
pub use pack::{
    is_lower_sha256_hex, PackDecision, ResourcePackError, ResourcePackManifest, SHA256_HEX_LEN,
};
pub use policy::{
    plan_backup_rotation, BackupRecord, BackupRotationPolicy, EvictionEntry, EvictionReason,
    ExplosionVerdict, QuotaPolicy, QuotaVerdict, RotationPlan,
};

use std::collections::BTreeMap;

/// 状态探测 MOTD 最大保留字节数（按 UTF-8 字符边界安全截断）。
pub const MAX_MOTD_BYTES: usize = 256;

/// 服务端内部状态源（包含敏感字段，不得直接对外发送）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerStatusSource {
    /// 公开欢迎语。
    pub motd: String,
    /// 当前在线人数。
    pub online_players: u32,
    /// 最大在线人数。
    pub max_players: u32,
    /// 公开采样名单上限。
    pub sample_limit: usize,
    /// 当前在线玩家显示名列表。
    pub online_names: Vec<String>,
    /// 协议版本号。
    pub protocol_version: u32,
    /// 启用玩法包摘要列表。
    pub enabled_packs: Vec<String>,
    /// 内部管理令牌（严禁对外泄露）。
    pub admin_token: String,
    /// 内部绑定的私有地址或数据库串（严禁对外泄露）。
    pub internal_endpoint: String,
    /// 内部运维备注（严禁对外泄露）。
    pub internal_notes: String,
}

/// 对外状态探测公开摘要（显式排除一切敏感字段）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublicStatus {
    /// 公开欢迎语（已裁剪首尾空白并按上限截断）。
    pub motd: String,
    /// 当前在线人数（不超过 `max_players`）。
    pub online_players: u32,
    /// 最大在线人数。
    pub max_players: u32,
    /// 采样名单上限。
    pub sample_limit: usize,
    /// 对外采样的玩家名（去除空名并按 `sample_limit` 截断）。
    pub sample_players: Vec<String>,
    /// 协议版本号。
    pub protocol_version: u32,
    /// 启用玩法包摘要（已排序去重）。
    pub enabled_packs: Vec<String>,
}

impl ServerStatusSource {
    /// 生成脱敏后的公开状态探测响应。
    #[must_use]
    pub fn to_public(&self) -> PublicStatus {
        let motd = truncate_utf8(self.motd.trim(), MAX_MOTD_BYTES).to_string();
        let online_players = self.online_players.min(self.max_players);
        let sample_players = self
            .online_names
            .iter()
            .map(|n| n.trim())
            .filter(|n| !n.is_empty())
            .take(self.sample_limit)
            .map(ToOwned::to_owned)
            .collect();

        let mut enabled_packs: Vec<String> = self
            .enabled_packs
            .iter()
            .map(|p| p.trim())
            .filter(|p| !p.is_empty())
            .map(ToOwned::to_owned)
            .collect();
        enabled_packs.sort();
        enabled_packs.dedup();

        PublicStatus {
            motd,
            online_players,
            max_players: self.max_players,
            sample_limit: self.sample_limit,
            sample_players,
            protocol_version: self.protocol_version,
            enabled_packs,
        }
    }
}

/// 进服行为准则确认错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RulesAckError {
    /// 玩家标识为空或仅含空白。
    EmptyPlayerId,
    /// 准则版本号必须大于 0。
    InvalidVersion,
    /// 提交的准则版本号与当前要求版本不一致。
    VersionMismatch {
        /// 服务端当前要求的版本号。
        required: u32,
        /// 客户端提交的版本号。
        submitted: u32,
    },
}

/// 玩家进服行为准则校验结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoinRuleStatus {
    /// 已确认当前版本，允许进服。
    Allowed,
    /// 尚未确认当前版本，需弹窗确认。
    RequiresAck {
        /// 当前要求确认的准则版本号。
        required_version: u32,
    },
}

/// 单名玩家最近一次确认的行为准则记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RulesAckRecord {
    /// 确认的准则版本号。
    pub version: u32,
    /// 确认时的逻辑游戏刻。
    pub accepted_tick: u64,
}

/// 进服行为准则版本确认注册表。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RulesAckRegistry {
    current_version: u32,
    records: BTreeMap<String, RulesAckRecord>,
}

impl RulesAckRegistry {
    /// 以指定初始版本号创建注册表。版本号小于 1 时返回 [`RulesAckError::InvalidVersion`]。
    pub fn new(current_version: u32) -> Result<Self, RulesAckError> {
        if current_version == 0 {
            return Err(RulesAckError::InvalidVersion);
        }
        Ok(Self {
            current_version,
            records: BTreeMap::new(),
        })
    }

    /// 返回当前要求确认的行为准则版本号。
    #[must_use]
    pub const fn current_version(&self) -> u32 {
        self.current_version
    }

    /// 升级行为准则版本号，旧版本确认记录会自动失效并要求重新确认。
    pub fn set_current_version(&mut self, version: u32) -> Result<(), RulesAckError> {
        if version == 0 {
            return Err(RulesAckError::InvalidVersion);
        }
        self.current_version = version;
        Ok(())
    }

    /// 记录玩家对指定版本行为准则的确认。
    pub fn acknowledge(
        &mut self,
        player_id: &str,
        version: u32,
        accepted_tick: u64,
    ) -> Result<RulesAckRecord, RulesAckError> {
        let player = player_id.trim();
        if player.is_empty() {
            return Err(RulesAckError::EmptyPlayerId);
        }
        if version == 0 {
            return Err(RulesAckError::InvalidVersion);
        }
        if version != self.current_version {
            return Err(RulesAckError::VersionMismatch {
                required: self.current_version,
                submitted: version,
            });
        }
        let record = RulesAckRecord {
            version,
            accepted_tick,
        };
        self.records.insert(player.to_string(), record);
        Ok(record)
    }

    /// 检查指定玩家是否已确认当前版本准则。
    #[must_use]
    pub fn check_join(&self, player_id: &str) -> JoinRuleStatus {
        let player = player_id.trim();
        if let Some(record) = self.records.get(player) {
            if record.version == self.current_version {
                return JoinRuleStatus::Allowed;
            }
        }
        JoinRuleStatus::RequiresAck {
            required_version: self.current_version,
        }
    }

    /// 读取指定玩家最近一次确认记录。
    #[must_use]
    pub fn record_of(&self, player_id: &str) -> Option<RulesAckRecord> {
        self.records.get(player_id.trim()).copied()
    }
}

fn truncate_utf8(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}
