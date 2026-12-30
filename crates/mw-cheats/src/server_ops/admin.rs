//! 结构化远程运维管理协议模型与令牌认证规则。
//!
//! 覆盖查状态、发公告、调规则、踢出、封禁与触发备份六类运维指令，
//! 以及常时间令牌校验与字段合法性验证。零依赖、无墙钟、无网络与磁盘 I/O。

use std::fmt;

/// 管理令牌最小字节长度。
pub const MIN_ADMIN_TOKEN_LEN: usize = 16;
/// 管理令牌最大字节长度。
pub const MAX_ADMIN_TOKEN_LEN: usize = 128;
/// 公告正文最大字节长度。
pub const MAX_BROADCAST_BYTES: usize = 256;
/// 玩家标识最大字节长度。
pub const MAX_PLAYER_ID_BYTES: usize = 64;
/// 踢封原因最大字节长度。
pub const MAX_REASON_BYTES: usize = 160;
/// 备份标签最大字节长度。
pub const MAX_BACKUP_LABEL_BYTES: usize = 64;
/// 响应详情最大字节长度。
pub const MAX_DETAIL_BYTES: usize = 256;

/// 远程运维管理错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdminError {
    /// 令牌格式不合规（长度越界或含空白/控制/非 ASCII 字符）。
    InvalidToken,
    /// 提交的令牌与服务端配置不匹配。
    Unauthorized,
    /// 必填文本字段为空或仅含空白。
    EmptyField(&'static str),
    /// 文本字段超过字节上限。
    FieldTooLong {
        /// 字段名。
        field: &'static str,
        /// 允许的最大字节数。
        max: usize,
    },
    /// 文本字段包含非法控制字符。
    ControlChar(&'static str),
    /// 规则版本号非法（必须大于 0）。
    InvalidVersion,
    /// 编解码失败。
    CodecError(&'static str),
}

/// 服务端运维管理令牌（`Debug` 输出显式脱敏）。
#[derive(Clone, PartialEq, Eq)]
pub struct AdminToken {
    secret: String,
}

impl fmt::Debug for AdminToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AdminToken")
            .field("len", &self.secret.len())
            .field("secret", &"<redacted>")
            .finish()
    }
}

impl AdminToken {
    /// 校验并构造管理令牌。
    pub fn new(raw: &str) -> Result<Self, AdminError> {
        let len = raw.len();
        if !(MIN_ADMIN_TOKEN_LEN..=MAX_ADMIN_TOKEN_LEN).contains(&len) {
            return Err(AdminError::InvalidToken);
        }
        if !raw.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(AdminError::InvalidToken);
        }
        Ok(Self {
            secret: raw.to_string(),
        })
    }

    /// 使用常时间字节比较核对外部提交的令牌。
    #[must_use]
    pub fn verify(&self, candidate: &str) -> bool {
        constant_time_eq(self.secret.as_bytes(), candidate.as_bytes())
    }
}

/// 结构化远程运维动作。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AdminAction {
    /// 查询服务端公开运行状态。
    QueryStatus,
    /// 向全服广播公告。
    Broadcast {
        /// 公告正文。
        message: String,
    },
    /// 调整当前要求确认的行为准则版本号。
    SetRulesVersion {
        /// 新的准则版本号（必须大于 0）。
        version: u32,
    },
    /// 踢出指定玩家。
    Kick {
        /// 目标玩家标识。
        player_id: String,
        /// 踢出原因说明。
        reason: String,
    },
    /// 封禁指定玩家。
    Ban {
        /// 目标玩家标识。
        player_id: String,
        /// 封禁原因说明。
        reason: String,
        /// 封禁持续的逻辑刻数；`None` 表示永久封禁。
        duration_ticks: Option<u64>,
    },
    /// 触发一次存档备份。
    TriggerBackup {
        /// 备份标签。
        label: String,
    },
}

/// 远程运维管理请求。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdminRequest {
    /// 客户端生成的请求流水号。
    pub request_id: u64,
    /// 发起请求时的逻辑游戏刻。
    pub issued_tick: u64,
    /// 具体运维动作。
    pub action: AdminAction,
}

/// 远程运维响应状态码。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdminResponseStatus {
    /// 执行成功。
    Ok,
    /// 令牌认证失败。
    Unauthorized,
    /// 请求字段或参数非法。
    BadRequest,
    /// 与当前服务端状态冲突。
    Conflict,
    /// 内部执行失败。
    InternalError,
}

/// 远程运维管理响应。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdminResponse {
    /// 对应的请求流水号。
    pub request_id: u64,
    /// 响应状态码。
    pub status: AdminResponseStatus,
    /// 简短结果说明（不得包含敏感凭据）。
    pub detail: String,
}

impl AdminRequest {
    /// 校验请求动作中各字段的合法性。
    pub fn validate(&self) -> Result<(), AdminError> {
        match &self.action {
            AdminAction::QueryStatus => Ok(()),
            AdminAction::Broadcast { message } => {
                validate_text_field("message", message, MAX_BROADCAST_BYTES, false)
            }
            AdminAction::SetRulesVersion { version } => {
                if *version == 0 {
                    Err(AdminError::InvalidVersion)
                } else {
                    Ok(())
                }
            }
            AdminAction::Kick { player_id, reason } => {
                validate_text_field("player_id", player_id, MAX_PLAYER_ID_BYTES, false)?;
                validate_text_field("reason", reason, MAX_REASON_BYTES, true)
            }
            AdminAction::Ban {
                player_id,
                reason,
                duration_ticks: _,
            } => {
                validate_text_field("player_id", player_id, MAX_PLAYER_ID_BYTES, false)?;
                validate_text_field("reason", reason, MAX_REASON_BYTES, true)
            }
            AdminAction::TriggerBackup { label } => {
                validate_text_field("label", label, MAX_BACKUP_LABEL_BYTES, false)
            }
        }
    }
}

impl AdminResponse {
    /// 校验响应详情字段的合法性。
    pub fn validate(&self) -> Result<(), AdminError> {
        validate_text_field("detail", &self.detail, MAX_DETAIL_BYTES, true)
    }
}

/// 先执行常时间令牌认证，再校验请求字段合法性。
pub fn authenticate_and_validate(
    expected: &AdminToken,
    presented: &str,
    request: &AdminRequest,
) -> Result<(), AdminError> {
    if !expected.verify(presented) {
        return Err(AdminError::Unauthorized);
    }
    request.validate()
}

fn validate_text_field(
    field: &'static str,
    value: &str,
    max_bytes: usize,
    allow_empty: bool,
) -> Result<(), AdminError> {
    if value.len() > max_bytes {
        return Err(AdminError::FieldTooLong {
            field,
            max: max_bytes,
        });
    }
    if value.bytes().any(|b| b < b' ' || b == 0x7f) {
        return Err(AdminError::ControlChar(field));
    }
    if !allow_empty && value.trim().is_empty() {
        return Err(AdminError::EmptyField(field));
    }
    Ok(())
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    let mut diff = a.len() ^ b.len();
    let max_len = a.len().max(b.len());
    for i in 0..max_len {
        let ab = a.get(i).copied().unwrap_or(0);
        let bb = b.get(i).copied().unwrap_or(0);
        diff |= usize::from(ab ^ bb);
    }
    diff == 0
}
