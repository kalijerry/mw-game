//! 证据包与预言机输出脱敏：用户主目录 `<HOME>`、显式令牌、敏感键值及 `Bearer`/`Basic` 认证头。

use mw_telemetry::crash::redact_user_paths;
use serde_json::Value;

/// 脱敏后的令牌占位符。
pub const REDACTED_TOKEN: &str = "<REDACTED_TOKEN>";

const SENSITIVE_KEYS: &[&str] = &[
    "authorization",
    "probe_token",
    "auth_token",
    "password",
    "api_key",
    "secret",
    "token",
];

pub(crate) fn is_sensitive_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    SENSITIVE_KEYS.contains(&lower.as_str())
}

/// 对纯文本执行用户主目录脱敏、显式令牌替换及最左单遍键值/认证头脱敏。
pub fn redact_text(input: &str, tokens: &[&str]) -> String {
    let mut out = redact_user_paths(input);
    for tok in tokens.iter().filter(|t| !t.is_empty()) {
        out = out.replace(tok, REDACTED_TOKEN);
    }
    scrub_secrets_leftmost(&out)
}

/// 递归脱敏 JSON 值中的敏感字段、用户主目录路径与探针令牌。
pub fn redact_json(value: &Value, tokens: &[&str]) -> Value {
    match value {
        Value::String(s) => Value::String(redact_text(s, tokens)),
        Value::Array(items) => Value::Array(items.iter().map(|v| redact_json(v, tokens)).collect()),
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| {
                    let cv = if is_sensitive_key(k) {
                        Value::String(REDACTED_TOKEN.into())
                    } else {
                        redact_json(v, tokens)
                    };
                    (redact_text(k, tokens), cv)
                })
                .collect(),
        ),
        other => other.clone(),
    }
}

fn scrub_secrets_leftmost(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let (mut i, mut copied) = (0usize, 0usize);
    while i < s.len() {
        if let Some((vs, ve)) = match_auth_cred(s, i).or_else(|| match_kv_secret(s, i)) {
            if &s[vs..ve] != REDACTED_TOKEN {
                out.push_str(&s[copied..vs]);
                out.push_str(REDACTED_TOKEN);
                copied = ve;
            }
            i = ve.max(i + 1);
            continue;
        }
        i += s[i..].chars().next().map_or(1, char::len_utf8);
    }
    out.push_str(&s[copied..]);
    out
}

fn is_word_boundary_before(bytes: &[u8], i: usize) -> bool {
    i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_')
}

fn skip_hspace(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len() && matches!(bytes[i], b' ' | b'\t') {
        i += 1;
    }
    i
}

fn match_ci(bytes: &[u8], pos: usize, pat: &str) -> bool {
    bytes
        .get(pos..pos + pat.len())
        .is_some_and(|sl| sl.eq_ignore_ascii_case(pat.as_bytes()))
}

fn match_auth_cred(s: &str, i: usize) -> Option<(usize, usize)> {
    let bytes = s.as_bytes();
    if !is_word_boundary_before(bytes, i) {
        return None;
    }
    for scheme in ["bearer", "basic"] {
        if !match_ci(bytes, i, scheme) {
            continue;
        }
        let after = i + scheme.len();
        if after >= bytes.len() || !matches!(bytes[after], b' ' | b'\t') {
            continue;
        }
        let vs = skip_hspace(bytes, after);
        if vs >= bytes.len() || matches!(bytes[vs], b'"' | b'\'') {
            return None;
        }
        let mut ve = vs;
        while ve < bytes.len()
            && !matches!(
                bytes[ve],
                b' ' | b'\t' | b'\r' | b'\n' | b'"' | b'\'' | b',' | b';' | b'}' | b')' | b']'
            )
        {
            ve += 1;
        }
        if ve > vs {
            return Some((vs, ve));
        }
    }
    None
}

fn match_kv_secret(s: &str, i: usize) -> Option<(usize, usize)> {
    let bytes = s.as_bytes();
    if !is_word_boundary_before(bytes, i) {
        return None;
    }
    for key in SENSITIVE_KEYS {
        if !match_ci(bytes, i, key) {
            continue;
        }
        let mut p = i + key.len();
        // 兼容普通引号（"token":）与转义 JSON 引号（\"token\":）。
        if bytes.get(p..p + 2) == Some(br#"\""#) {
            p += 2;
        } else if matches!(bytes.get(p), Some(b'"' | b'\'')) {
            p += 1;
        }
        p = skip_hspace(bytes, p);
        let sep = *bytes.get(p)?;
        if sep != b':' && sep != b'=' {
            continue;
        }
        let vs = skip_hspace(bytes, p + 1);
        if vs >= bytes.len() {
            return None;
        }
        if *key == "authorization" && match_auth_cred(s, vs).is_some() {
            return match_auth_cred(s, vs);
        }
        return parse_value_span(bytes, vs);
    }
    None
}

fn parse_value_span(bytes: &[u8], start: usize) -> Option<(usize, usize)> {
    if bytes.get(start..start + 2) == Some(br#"\""#) {
        let vs = start + 2;
        let mut ve = vs;
        while ve < bytes.len() {
            if bytes.get(ve..ve + 2) == Some(br#"\""#) {
                break;
            }
            ve += if bytes[ve] == b'\\' && ve + 1 < bytes.len() {
                2
            } else {
                1
            };
        }
        return (ve > vs).then_some((vs, ve));
    }
    if matches!(bytes[start], b'"' | b'\'') {
        let quote = bytes[start];
        let vs = start + 1;
        let mut ve = vs;
        while ve < bytes.len() && bytes[ve] != quote {
            ve += if bytes[ve] == b'\\' && ve + 1 < bytes.len() {
                2
            } else {
                1
            };
        }
        return (ve > vs).then_some((vs, ve));
    }
    let mut ve = start;
    while ve < bytes.len()
        && !matches!(
            bytes[ve],
            b' ' | b'\t' | b'\r' | b'\n' | b'"' | b'\'' | b',' | b';' | b'&' | b'}' | b']' | b')'
        )
    {
        ve += 1;
    }
    (ve > start).then_some((start, ve))
}
