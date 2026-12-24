//! 路标聊天分享的编解码与安全校验：长度上限、控制字符清洗、维度与坐标范围限制。

use crate::state::{dim_ok, group_ok};
use crate::{GROUP_MAX, NAME_MAX};
use mw_runtime::Coord;

/// 聊天分享消息的固定前缀（不随客户端语言变化，便于跨语言接收解析）。
pub const SHARE_PREFIX: &str = "[WP] ";
/// 单条路标分享消息允许的最大 UTF-8 字节长度（低于服务端聊天上限 `512`）。
pub const MAX_SHARE_LINE_BYTES: usize = 300;
/// 分享消息中允许的坐标绝对值上限（与世界水平边界一致，防止异常值注入）。
const SHARE_COORD_LIMIT: Coord = 30_000_000;

/// 经安全解析后得到的分享路标。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedWaypoint {
    /// 维度标识（仅限小写字母、数字、`_'`、`:`、`-`）。
    pub dim: String,
    /// 方块坐标 `[x, y, z]`。
    pub pos: [Coord; 3],
    /// 路标名称（已去控制字符、非空、不超过 [`NAME_MAX`] 字）。
    pub name: String,
    /// 可选分组名（空串表示未分组；非空时满足 [`group_ok`]）。
    pub group: String,
}

fn share_dim_ok(dim: &str) -> bool {
    dim_ok(dim)
        && dim.len() <= 48
        && dim.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b':' | b'-')
        })
}

fn sanitize_name(raw: &str) -> Result<String, String> {
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_control())
        .map(|c| if c == '|' { '/' } else { c })
        .collect();
    let name: String = cleaned.trim().chars().take(NAME_MAX).collect();
    let name = name.trim().to_owned();
    if name.is_empty() {
        return Err("路标名称不能为空".into());
    }
    Ok(name)
}

fn sanitize_group(raw: &str) -> Result<String, String> {
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_control() && !c.is_whitespace() && *c != '|')
        .take(GROUP_MAX)
        .collect();
    if cleaned.is_empty() || cleaned == "-" {
        return Ok(String::new());
    }
    if !group_ok(&cleaned) {
        return Err("路标分组无效".into());
    }
    Ok(cleaned)
}

/// 将路标编码为安全的单行聊天分享文本。
pub fn format_share(dim: &str, pos: [Coord; 3], name: &str, group: &str) -> Result<String, String> {
    if !share_dim_ok(dim) {
        return Err("维度标识无效".into());
    }
    if pos
        .iter()
        .any(|v| v.unsigned_abs() > SHARE_COORD_LIMIT as u64)
    {
        return Err("路标坐标超出允许范围".into());
    }
    let name = sanitize_name(name)?;
    let group = sanitize_group(group)?;
    let [x, y, z] = pos;
    let line = if group.is_empty() {
        format!("{SHARE_PREFIX}{dim} | {x} {y} {z} | {name}")
    } else {
        format!("{SHARE_PREFIX}{dim} | {x} {y} {z} | #{group} | {name}")
    };
    if line.len() > MAX_SHARE_LINE_BYTES {
        return Err("路标分享内容过长".into());
    }
    Ok(line)
}

/// 解析来自聊天消息的路标分享文本；格式不符、超长或含控制字符时返回 `None`。
pub fn parse_share(text: &str) -> Option<SharedWaypoint> {
    if text.len() > MAX_SHARE_LINE_BYTES || text.chars().any(char::is_control) {
        return None;
    }
    let body = text.strip_prefix(SHARE_PREFIX)?;
    let parts: Vec<&str> = body.split(" | ").collect();
    let (dim, coords, group, raw_name) = match parts.as_slice() {
        [dim, coords, name] => (*dim, *coords, String::new(), *name),
        [dim, coords, grp, name] => {
            let g = grp.strip_prefix('#')?;
            if !group_ok(g) {
                return None;
            }
            (*dim, *coords, g.to_owned(), *name)
        }
        _ => return None,
    };
    if !share_dim_ok(dim) {
        return None;
    }
    let nums: Vec<&str> = coords.split_ascii_whitespace().collect();
    let [xs, ys, zs] = nums.as_slice() else {
        return None;
    };
    let pos: [Coord; 3] = [xs.parse().ok()?, ys.parse().ok()?, zs.parse().ok()?];
    if pos
        .iter()
        .any(|v| v.unsigned_abs() > SHARE_COORD_LIMIT as u64)
    {
        return None;
    }
    let trimmed_name = raw_name.trim();
    if trimmed_name.is_empty() || trimmed_name.chars().count() > NAME_MAX {
        return None;
    }
    Some(SharedWaypoint {
        dim: dim.to_owned(),
        pos,
        name: trimmed_name.to_owned(),
        group,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_and_parse_round_trip_with_and_without_group() {
        let plain = format_share("base-overworld", [12, 64, -35], "主基地", "").unwrap();
        assert_eq!(plain, "[WP] base-overworld | 12 64 -35 | 主基地");
        assert_eq!(
            parse_share(&plain),
            Some(SharedWaypoint {
                dim: "base-overworld".into(),
                pos: [12, 64, -35],
                name: "主基地".into(),
                group: String::new(),
            })
        );

        let grouped = format_share("base:nether", [-9, 70, 88], "堡垒", "矿洞").unwrap();
        assert_eq!(grouped, "[WP] base:nether | -9 70 88 | #矿洞 | 堡垒");
        assert_eq!(
            parse_share(&grouped),
            Some(SharedWaypoint {
                dim: "base:nether".into(),
                pos: [-9, 70, 88],
                name: "堡垒".into(),
                group: "矿洞".into(),
            })
        );
    }

    #[test]
    fn parser_rejects_injection_control_chars_and_oversized_payloads() {
        assert_eq!(parse_share("hello world"), None);
        assert_eq!(parse_share("[WP] base-overworld | 1 2 3 | a\nb"), None);
        assert_eq!(parse_share("[WP] BAD/DIM | 1 2 3 | ok"), None);
        assert_eq!(parse_share("[WP] base-overworld | 1 2 | ok"), None);
        assert_eq!(parse_share("[WP] base-overworld | 99999999 2 3 | ok"), None);
        assert_eq!(
            parse_share(&format!("[WP] base-overworld | {} 0 0 | ok", i64::MIN)),
            None
        );
        assert_eq!(
            parse_share(&format!("[WP] base-overworld | {} 0 0 | ok", i64::MAX)),
            None
        );
        assert!(format_share("base-overworld", [i64::MIN, 0, 0], "bad", "").is_err());
        assert_eq!(parse_share("[WP] base-overworld | 1 2 3 | # | ok"), None);
        assert_eq!(parse_share("[WP] base-overworld | 1 2 3 | #- | ok"), None);
        assert_eq!(parse_share("[WP] base-overworld | 1 2 3 | #a b | ok"), None);
        let too_long_name = "名".repeat(NAME_MAX + 1);
        assert_eq!(
            parse_share(&format!("[WP] base-overworld | 1 2 3 | {too_long_name}")),
            None
        );
        // 含分隔符的名称在编码时被安全清洗。
        let sanitized = format_share("base-overworld", [1, 2, 3], "a | b\n", "组 1").unwrap();
        let parsed = parse_share(&sanitized).unwrap();
        assert_eq!(parsed.name, "a / b");
        assert_eq!(parsed.group, "组1");
    }
}
