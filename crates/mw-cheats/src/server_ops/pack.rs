//! 托管资源包 URL 与 SHA-256 校验清单。
//!
//! 仅接受合法 `http://` / `https://` 地址与 64 位小写十六进制 SHA-256 摘要，
//! 校验失败或玩家拒绝时一律返回安全回退内置资源决策。

/// SHA-256 摘要小写十六进制固定长度。
pub const SHA256_HEX_LEN: usize = 64;

/// 托管资源包清单错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourcePackError {
    /// URL 非法（仅允许无空白/控制字符的 `http://` 或 `https://` 地址且主机非空）。
    InvalidUrl,
    /// SHA-256 摘要非法（必须为恰好 64 位小写十六进制字符）。
    InvalidSha256,
}

/// 托管资源包清单。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourcePackManifest {
    /// 托管下载 URL。
    url: String,
    /// 期望的 64 位小写十六进制 SHA-256 摘要。
    sha256: String,
    /// 是否建议强制提示玩家下载。
    pub required: bool,
}

/// 资源包校验与回退决策。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackDecision {
    /// 校验通过，允许加载托管资源包。
    Apply,
    /// 玩家拒绝下载，安全回退内置资源。
    DeclinedFallback,
    /// 实测摘要格式不合规，安全回退内置资源。
    InvalidDigestFallback,
    /// 实测摘要与清单不一致，安全回退内置资源。
    MismatchFallback,
}

impl ResourcePackManifest {
    /// 校验并构造托管资源包清单。
    pub fn new(url: &str, sha256: &str, required: bool) -> Result<Self, ResourcePackError> {
        let trimmed_url = url.trim();
        if !is_valid_pack_url(trimmed_url) {
            return Err(ResourcePackError::InvalidUrl);
        }
        if !is_lower_sha256_hex(sha256) {
            return Err(ResourcePackError::InvalidSha256);
        }
        Ok(Self {
            url: trimmed_url.to_string(),
            sha256: sha256.to_string(),
            required,
        })
    }

    /// 返回校验通过的托管 URL。
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// 返回 64 位小写十六进制 SHA-256 摘要。
    #[must_use]
    pub fn sha256(&self) -> &str {
        &self.sha256
    }

    /// 结合客户端确认状态与实测摘要，给出加载或安全回退决定。
    #[must_use]
    pub fn resolve(&self, client_accepted: bool, actual_sha256: Option<&str>) -> PackDecision {
        if !client_accepted {
            return PackDecision::DeclinedFallback;
        }
        let Some(actual) = actual_sha256 else {
            return PackDecision::InvalidDigestFallback;
        };
        if !is_lower_sha256_hex(actual) {
            return PackDecision::InvalidDigestFallback;
        }
        if actual == self.sha256 {
            PackDecision::Apply
        } else {
            PackDecision::MismatchFallback
        }
    }
}

/// 判断字符串是否为合法的 64 位小写十六进制 SHA-256 摘要。
#[must_use]
pub fn is_lower_sha256_hex(s: &str) -> bool {
    s.len() == SHA256_HEX_LEN && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_valid_pack_url(url: &str) -> bool {
    if url.is_empty() || url.bytes().any(|b| b <= b' ' || b == 0x7f) {
        return false;
    }
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"));
    let Some(after_scheme) = rest else {
        return false;
    };
    let host = after_scheme.split(['/', '?', '#']).next().unwrap_or("");
    !host.is_empty()
}
