//! 现场快照包脱敏清洗：叠加通用用户目录、URL 查询串、JSON、引号值、Bearer 与 JWT 掩码。

use crate::text::Redactor;

const SENSITIVE_KEYS: &[&str] = &[
    "seed", "token", "ticket", "password", "passwd", "secret", "auth", "cookie", "session",
    "account", "player", "user", "name", "addr", "host", "ip", "server", "endpoint", "home", "dir",
    "path", "chat", "email", "key",
];

const SECRET_FIELDS: &[&str] = &[
    "token", "ticket", "password", "passwd", "secret", "seed", "auth", "cookie", "key",
];

/// 判断设置键名是否敏感（种子、令牌、地址、账号、路径、聊天等一律不导出）。
pub fn is_sensitive_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    SENSITIVE_KEYS.iter().any(|word| lower.contains(word))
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

/// 在 [`Redactor::apply`] 基础上，全面清洗通用用户目录、敏感键值、Bearer 与 JWT。
pub fn sanitize_text(redactor: &Redactor, input: &str) -> String {
    let step1 = mask_user_homes(input);
    let step2 = mask_bearer(&step1);
    let step3 = mask_kv_secrets(&step2);
    let step4 = mask_jwt(&step3);
    redactor.apply(&step4)
}

fn is_path_end(b: u8) -> bool {
    matches!(
        b,
        b'/' | b'\\'
            | b' '
            | b'\t'
            | b'\r'
            | b'\n'
            | b'"'
            | b'\''
            | b','
            | b';'
            | b')'
            | b']'
            | b'}'
    )
}

/// 掩码任意用户的 `/home/<user>`、`/Users/<user>`、`C:\Users\<user>`、`C:/Users/<user>`。
fn mask_user_homes(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < bytes.len() {
        let matched = ["/home/", "/Users/", "C:\\Users\\", "C:/Users/"]
            .into_iter()
            .find(|p| input[i..].starts_with(p));
        if let Some(prefix) = matched {
            let after = i + prefix.len();
            let mut end = after;
            while end < bytes.len() && !is_path_end(bytes[end]) {
                end += 1;
            }
            if end > after {
                out.push_str("<HOME>");
                i = end;
                continue;
            }
        }
        let ch = input[i..].chars().next().unwrap_or(' ');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// 掩码 `Bearer <tok>`（支持 `Authorization:Bearer <tok>` 或带空格、`=` 分隔）。
fn mask_bearer(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let is_bearer = input.len() - i >= 6
            && input.is_char_boundary(i + 6)
            && input[i..i + 6].eq_ignore_ascii_case("bearer")
            && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric());
        if is_bearer {
            let mut j = i + 6;
            if j < bytes.len() && matches!(bytes[j], b' ' | b'\t' | b'=' | b':') {
                out.push_str(&input[i..j]);
                while j < bytes.len() && matches!(bytes[j], b' ' | b'\t' | b'=' | b':') {
                    out.push(bytes[j] as char);
                    j += 1;
                }
                let start = j;
                while j < bytes.len()
                    && !matches!(
                        bytes[j],
                        b' ' | b'\t' | b'\r' | b'\n' | b'"' | b'\'' | b',' | b';' | b'}' | b'&'
                    )
                {
                    j += 1;
                }
                if j > start {
                    out.push_str("<secret>");
                    i = j;
                    continue;
                }
            }
        }
        let ch = input[i..].chars().next().unwrap_or(' ');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.')
}

fn is_secret_field_name(name: &str) -> bool {
    let kl = name.to_ascii_lowercase();
    SECRET_FIELDS.iter().any(|s| {
        kl == *s
            || kl.ends_with(&format!("_{s}"))
            || kl.ends_with(&format!("-{s}"))
            || kl.ends_with(&format!(".{s}"))
    })
}

/// 掩码 `key=val`、`?key=val&...`、`{"key":"val"}`、`key:val`（含带空格引号值）。
fn mask_kv_secrets(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < bytes.len() {
        if is_ident_byte(bytes[i]) {
            let start = i;
            while i < bytes.len() && is_ident_byte(bytes[i]) {
                i += 1;
            }
            let key = &input[start..i];
            out.push_str(key);
            if !is_secret_field_name(key) {
                continue;
            }
            // 可选闭合引号（JSON `"token": "val"`）
            let mut j = i;
            if j < bytes.len() && matches!(bytes[j], b'"' | b'\'') {
                out.push(bytes[j] as char);
                j += 1;
            }
            if j >= bytes.len() || !matches!(bytes[j], b'=' | b':') {
                i = j;
                continue;
            }
            out.push(bytes[j] as char);
            j += 1;
            while j < bytes.len() && matches!(bytes[j], b' ' | b'\t') {
                out.push(bytes[j] as char);
                j += 1;
            }
            if j >= bytes.len() {
                i = j;
                continue;
            }
            if matches!(bytes[j], b'"' | b'\'') {
                let quote = bytes[j];
                out.push(quote as char);
                j += 1;
                while j < bytes.len() && bytes[j] != quote {
                    if bytes[j] == b'\\' && j + 1 < bytes.len() {
                        j += 2;
                    } else {
                        j += 1;
                    }
                }
                out.push_str("<secret>");
                if j < bytes.len() {
                    out.push(quote as char);
                    j += 1;
                }
                i = j;
                continue;
            }
            let val_start = j;
            while j < bytes.len()
                && !matches!(
                    bytes[j],
                    b' ' | b'\t'
                        | b'\r'
                        | b'\n'
                        | b'&'
                        | b','
                        | b';'
                        | b')'
                        | b']'
                        | b'}'
                        | b'"'
                        | b'\''
                )
            {
                j += 1;
            }
            if j > val_start {
                out.push_str("<secret>");
                i = j;
            } else {
                i = j;
            }
            continue;
        }
        let ch = input[i..].chars().next().unwrap_or(' ');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// 掩码形如 `eyJ...<dot>...<dot>...` 的 JWT 串。
fn mask_jwt(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < bytes.len() {
        if input[i..].starts_with("eyJ") {
            let mut j = i;
            let mut dots = 0usize;
            while j < bytes.len()
                && (bytes[j].is_ascii_alphanumeric() || matches!(bytes[j], b'-' | b'_' | b'.'))
            {
                if bytes[j] == b'.' {
                    dots += 1;
                }
                j += 1;
            }
            if j - i >= 20 && dots >= 2 {
                out.push_str("<secret>");
                i = j;
                continue;
            }
        }
        let ch = input[i..].chars().next().unwrap_or(' ');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}
