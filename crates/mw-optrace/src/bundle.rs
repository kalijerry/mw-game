//! 现场打包快照：最近 60 秒的时间线、操作记录、按键输入、收发消息头、日志与设置。
//!
//! - 默认开启脱敏（复用 [`crate::text::Redactor`] 并额外拦截令牌、票据、种子与聊天内容）。
//! - 存档切片和内存转储为单独可选项，默认 `None`（关闭）。
//! - 二进制格式见 [`encode`] / [`decode`]，固定 60 秒环形缓冲见 [`InputNetRings`]，
//!   `mw-diag/1` 文本报告见 [`report`]。

mod codec;
mod decode;
mod ring;
mod text;

pub use codec::{encode, BundleError, VERSION};
pub use decode::decode;
pub use ring::InputNetRings;
pub use text::report;

use crate::text::Redactor;

/// 默认回看窗口时长：60 秒（微秒）。
pub const WINDOW_US: u64 = 60_000_000;
/// 按键输入环形缓冲最大条数。
pub const MAX_KEYS: usize = 2048;
/// 收发消息头环形缓冲最大条数。
pub const MAX_MESSAGES: usize = 4096;
/// 日志最大条数。
pub const MAX_LOGS: usize = 1024;
/// 设置项最大条数。
pub const MAX_SETTINGS: usize = 128;
/// 单个内嵌诊断节（如 `.mwop`、`.mwtrace`、`.mwchunks`）最大字节数。
pub const MAX_SECTION_BYTES: usize = 32 * 1024 * 1024;
/// 单个可选附件（存档切片 / 内存转储）最大字节数。
pub const MAX_ATTACHMENT_BYTES: usize = 64 * 1024 * 1024;
/// 单条键名/消息头类型/日志目标最大字节数。
pub const MAX_SMALL_STR: usize = 128;
/// 单条日志消息或设置值最大字节数。
pub const MAX_TEXT_STR: usize = 1024;

/// 现场包元信息。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BundleMeta {
    /// 版本或提交号。
    pub build: String,
    /// 操作系统。
    pub os: String,
    /// CPU 架构。
    pub arch: String,
    /// 显卡名称摘要。
    pub gpu: String,
    /// 是否为连接远端服务端的联机模式。
    pub remote: bool,
    /// 覆盖窗口起点的 Unix 毫秒时间戳。
    pub start_unix_ms: u64,
    /// 覆盖窗口时长（微秒）。
    pub span_us: u64,
}

/// 一条按键输入记录（仅物理键名与动作，绝不含输入的文本字符）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeySample {
    /// 相对窗口起点的微秒时刻。
    pub t_us: u64,
    /// 物理键名（如 `KeyW`、`F9`）。
    pub key: String,
    /// `true` 为按下，`false` 为松开。
    pub down: bool,
    /// 是否为按住自动重复。
    pub repeat: bool,
}

/// 消息方向。
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MsgDir {
    /// 本机发出。
    Tx = 0,
    /// 本机收到。
    Rx = 1,
}

impl MsgDir {
    /// 从单字节还原；未知值返回 `None`。
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Tx),
            1 => Some(Self::Rx),
            _ => None,
        }
    }

    /// 供文本使用的短名。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Tx => "tx",
            Self::Rx => "rx",
        }
    }
}

/// 一条收发消息头（不含消息体、聊天内容或网络地址）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MsgHeader {
    /// 相对窗口起点的微秒时刻。
    pub t_us: u64,
    /// 收发方向。
    pub dir: MsgDir,
    /// 消息类型名（如 `chunks`、`spawn`、`roster`）。
    pub kind: String,
    /// 载荷字节数（未知时为 0）。
    pub bytes: u32,
    /// 处理或收发是否成功。
    pub ok: bool,
}

/// 一条日志记录。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogSample {
    /// 相对窗口起点的微秒时刻。
    pub t_us: u64,
    /// 日志级别（如 `info`、`warn`、`error`）。
    pub level: String,
    /// 日志来源模块。
    pub target: String,
    /// 脱敏后的日志内容。
    pub message: String,
}

/// 一份完整的现场快照包（`.mwbundle`）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SnapshotBundle {
    /// 元信息（版本、平台、时间窗口）。
    pub meta: BundleMeta,
    /// 脱敏后的非敏感设置键值。
    pub settings: Vec<(String, String)>,
    /// 最近 60 秒按键输入。
    pub keys: Vec<KeySample>,
    /// 最近 60 秒收发消息头。
    pub messages: Vec<MsgHeader>,
    /// 最近 60 秒日志。
    pub logs: Vec<LogSample>,
    /// 内嵌 `.mwop` 字节流。
    pub ops_bytes: Vec<u8>,
    /// 内嵌 `.mwtrace` 字节流。
    pub trace_bytes: Vec<u8>,
    /// 可选内嵌 `.mwchunks` 字节流。
    pub chunks_bytes: Vec<u8>,
    /// 可选存档切片（默认 `None`）。
    pub save_slice: Option<Vec<u8>>,
    /// 可选内存转储摘要（默认 `None`）。
    pub mem_dump: Option<Vec<u8>>,
    /// 是否已完成默认脱敏。
    pub redacted: bool,
}

impl SnapshotBundle {
    /// 对包内所有文本字段执行默认脱敏，并剔除敏感设置键。
    pub fn redact(&mut self, redactor: &Redactor) {
        self.meta.build = sanitize_text(redactor, &self.meta.build);
        self.meta.os = sanitize_text(redactor, &self.meta.os);
        self.meta.arch = sanitize_text(redactor, &self.meta.arch);
        self.meta.gpu = sanitize_text(redactor, &self.meta.gpu);

        self.settings.retain(|(k, _)| !is_sensitive_key(k));
        for (k, v) in &mut self.settings {
            *k = truncate_utf8(&sanitize_text(redactor, k), MAX_SMALL_STR).to_owned();
            *v = truncate_utf8(&sanitize_text(redactor, v), MAX_TEXT_STR).to_owned();
        }
        self.settings.truncate(MAX_SETTINGS);

        for k in &mut self.keys {
            k.key = truncate_utf8(&sanitize_text(redactor, &k.key), MAX_SMALL_STR).to_owned();
        }
        self.keys.truncate(MAX_KEYS);

        for m in &mut self.messages {
            m.kind = truncate_utf8(&sanitize_text(redactor, &m.kind), MAX_SMALL_STR).to_owned();
        }
        self.messages.truncate(MAX_MESSAGES);

        for l in &mut self.logs {
            l.level = truncate_utf8(&sanitize_text(redactor, &l.level), MAX_SMALL_STR).to_owned();
            l.target = truncate_utf8(&sanitize_text(redactor, &l.target), MAX_SMALL_STR).to_owned();
            if is_chat_log(&l.target, &l.message) {
                l.message = "<chat_redacted>".to_owned();
            } else {
                l.message =
                    truncate_utf8(&sanitize_text(redactor, &l.message), MAX_TEXT_STR).to_owned();
            }
        }
        self.logs.truncate(MAX_LOGS);
        self.redacted = true;
    }
}

/// 按 UTF-8 字符边界安全截断。
pub(crate) fn truncate_utf8(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// 判断设置键名是否敏感（种子、令牌、地址、账号、路径、聊天等一律不导出）。
pub fn is_sensitive_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    [
        "seed", "token", "ticket", "password", "passwd", "secret", "auth", "cookie", "session",
        "account", "player", "user", "name", "addr", "host", "ip", "server", "endpoint", "home",
        "dir", "path", "chat", "email", "key",
    ]
    .iter()
    .any(|word| lower.contains(word))
}

/// 判断日志是否可能包含聊天内容。
pub fn is_chat_log(target: &str, message: &str) -> bool {
    let t = target.to_ascii_lowercase();
    let m = message.to_ascii_lowercase();
    t.contains("chat")
        || t.contains("say")
        || t.contains("whisper")
        || m.contains("<chat>")
        || m.contains("chat:")
        || m.contains("聊天:")
        || m.contains("聊天：")
}

/// 在 [`Redactor::apply`] 基础上，额外掩码 `token=`、`ticket=`、`seed=`、`Bearer ...` 等敏感片段。
pub fn sanitize_text(redactor: &Redactor, input: &str) -> String {
    let base = redactor.apply(input);
    let mut out = Vec::new();
    let mut hide_next_bearer = false;
    for tok in base.split_whitespace() {
        if hide_next_bearer {
            out.push("<secret>".to_owned());
            hide_next_bearer = false;
            continue;
        }
        let lower = tok.to_ascii_lowercase();
        if lower == "bearer" {
            out.push("bearer".to_owned());
            hide_next_bearer = true;
            continue;
        }
        if let Some((k, _)) = tok.split_once('=') {
            let kl = k.to_ascii_lowercase();
            if [
                "token", "ticket", "password", "passwd", "secret", "seed", "auth", "cookie", "key",
            ]
            .iter()
            .any(|s| kl == *s || kl.ends_with(&format!("_{s}")) || kl.ends_with(&format!(".{s}")))
            {
                out.push(format!("{k}=<secret>"));
                continue;
            }
        }
        if let Some((k, _)) = tok.split_once(':') {
            let kl = k.to_ascii_lowercase();
            if [
                "token", "ticket", "password", "passwd", "secret", "seed", "auth", "cookie",
            ]
            .iter()
            .any(|s| kl == *s)
            {
                out.push(format!("{k}:<secret>"));
                continue;
            }
        }
        if tok.starts_with("eyJ") && tok.len() >= 20 && tok.contains('.') {
            out.push("<secret>".to_owned());
            continue;
        }
        out.push(tok.to_owned());
    }
    out.join(" ")
}
