//! 短房间码：把 16 字节房间标识派生为易读的 8 位无歧义字符（去掉 0/1/I/O）。
use aws_lc_rs::digest;

/// 规范化后的房间码字符数。
pub const ROOM_CODE_LEN: usize = 8;

/// 32 个易区分的大写字母与数字（不含 `0`、`1`、`I`、`O`）。
const ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// 由房间标识派生 8 位房间码（取 SHA-256 前 40 位按 5 位一组编码）。
pub fn derive_room_code(room: &[u8; 16]) -> [u8; ROOM_CODE_LEN] {
    let hash = digest::digest(&digest::SHA256, room);
    let b = hash.as_ref();
    let bits: u64 = (u64::from(b[0]) << 32)
        | (u64::from(b[1]) << 24)
        | (u64::from(b[2]) << 16)
        | (u64::from(b[3]) << 8)
        | u64::from(b[4]);
    let mut out = [0u8; ROOM_CODE_LEN];
    for (i, ch) in out.iter_mut().enumerate() {
        let idx = ((bits >> (35 - i * 5)) & 0x1f) as usize;
        *ch = ALPHABET[idx];
    }
    out
}

/// 格式化为便于口头或文字传递的 `XXXX-XXXX` 形式。
pub fn format_room_code(code: &[u8; ROOM_CODE_LEN]) -> String {
    let head = std::str::from_utf8(&code[..4]).unwrap_or("????");
    let tail = std::str::from_utf8(&code[4..]).unwrap_or("????");
    format!("{head}-{tail}")
}

/// 解析玩家输入的房间码：忽略空白、`-` 与 `_`，统一转为大写并校验字符表。
pub fn parse_room_code(input: &str) -> Option<[u8; ROOM_CODE_LEN]> {
    let mut out = [0u8; ROOM_CODE_LEN];
    let mut len = 0;
    for ch in input.chars() {
        if ch.is_whitespace() || ch == '-' || ch == '_' {
            continue;
        }
        if !ch.is_ascii() || len >= ROOM_CODE_LEN {
            return None;
        }
        let upper = ch.to_ascii_uppercase() as u8;
        if !ALPHABET.contains(&upper) {
            return None;
        }
        out[len] = upper;
        len += 1;
    }
    (len == ROOM_CODE_LEN).then_some(out)
}

/// 拆分 `房间码` 或 `房间码@中继地址` 写法。中继地址留空时返回 `None`。
pub fn split_room_target(input: &str) -> Option<([u8; ROOM_CODE_LEN], Option<&str>)> {
    let trimmed = input.trim();
    match trimmed.split_once('@') {
        Some((code_part, relay_part)) => {
            let relay = relay_part.trim();
            let relay = (!relay.is_empty()).then_some(relay);
            Some((parse_room_code(code_part)?, relay))
        }
        None => Some((parse_room_code(trimmed)?, None)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_code_derives_formats_and_parses() {
        let code = derive_room_code(&[42; 16]);
        let shown = format_room_code(&code);
        assert_eq!(shown.len(), 9);
        assert_eq!(shown.as_bytes()[4], b'-');
        assert_eq!(parse_room_code(&shown), Some(code));
        assert_eq!(
            parse_room_code(&format!(" {} ", shown.to_lowercase())),
            Some(code)
        );
        assert_eq!(parse_room_code("ABCD0EFG"), None);
        assert_eq!(parse_room_code("ABCD1EFG"), None);
        assert_eq!(parse_room_code("ABCDIEFG"), None);
        assert_eq!(parse_room_code("ABCDOEFG"), None);
        assert_eq!(parse_room_code("ABC"), None);
    }

    #[test]
    fn split_room_target_supports_optional_relay() {
        let code = derive_room_code(&[7; 16]);
        let shown = format_room_code(&code);
        assert_eq!(split_room_target(&shown), Some((code, None)));
        assert_eq!(
            split_room_target(&format!(" {shown} @ 127.0.0.1:4600 ")),
            Some((code, Some("127.0.0.1:4600")))
        );
        assert_eq!(split_room_target("127.0.0.1:28080"), None);
    }
}
