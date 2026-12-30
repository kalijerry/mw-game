//! `key = value` 格式数据包清单文本解析与字段校验。

use std::collections::{BTreeMap, BTreeSet};

use super::{check_id, DepError};
use crate::datapack::{DataPackManifest, ResourceCategory};

/// 清单文本解析结果：基础清单元数据与前置依赖集合。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedManifest {
    /// 解析并校验通过的数据包清单。
    pub manifest: DataPackManifest,
    /// 清单中声明的前置依赖包 ID 集合。
    pub requires: BTreeSet<String>,
}

fn parse_err(line: usize, reason: impl Into<String>) -> DepError {
    DepError::ManifestParse {
        line,
        reason: reason.into(),
    }
}

/// 解析 `key = value` 清单文本并校验版本、分类与依赖标识（忽略空行与 `#` 注释）。
///
/// 支持字段：`id`（必填）、`format_version`（必填）、`description`、`enabled`、
/// `categories`（逗号分隔）、`depends`（逗号分隔）。
pub fn parse_manifest_text(text: &str, expected_format: u32) -> Result<ParsedManifest, DepError> {
    let mut kv: BTreeMap<&str, (usize, &str)> = BTreeMap::new();
    for (idx, raw) in text.lines().enumerate() {
        let (ln, line) = (idx + 1, raw.trim());
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (k, v) = line
            .split_once('=')
            .ok_or_else(|| parse_err(ln, "expected 'key = value'"))?;
        if kv.insert(k.trim(), (ln, v.trim())).is_some() {
            return Err(parse_err(ln, format!("duplicate key '{}'", k.trim())));
        }
    }
    fn csv(v: &str) -> impl Iterator<Item = &str> {
        v.split(',').map(str::trim).filter(|s| !s.is_empty())
    }
    let id = kv
        .remove("id")
        .ok_or_else(|| parse_err(0, "missing required key 'id'"))?
        .1
        .to_owned();
    let (vln, ver) = kv
        .remove("format_version")
        .ok_or_else(|| parse_err(0, "missing required key 'format_version'"))?;
    let format_version = ver
        .parse()
        .map_err(|_| parse_err(vln, format!("invalid format_version '{ver}'")))?;
    let description = kv
        .remove("description")
        .map(|(_, v)| v)
        .unwrap_or("")
        .to_owned();
    let enabled = match kv.remove("enabled") {
        Some((ln, v)) => v
            .parse()
            .map_err(|_| parse_err(ln, format!("invalid boolean '{v}'")))?,
        None => true,
    };
    let mut categories = BTreeSet::new();
    if let Some((ln, v)) = kv.remove("categories") {
        for s in csv(v) {
            categories.insert(
                ResourceCategory::from_word(s)
                    .ok_or_else(|| parse_err(ln, format!("unknown category '{s}'")))?,
            );
        }
    }
    let mut requires = BTreeSet::new();
    if let Some((_, v)) = kv.remove("depends") {
        for s in csv(v) {
            check_id(s)?;
            requires.insert(s.to_owned());
        }
    }
    if let Some((key, (ln, _))) = kv.into_iter().next() {
        return Err(parse_err(ln, format!("unknown key '{key}'")));
    }
    let manifest = DataPackManifest {
        id,
        format_version,
        description,
        enabled,
        categories,
    };
    manifest.validate(expected_format)?;
    Ok(ParsedManifest { manifest, requires })
}
