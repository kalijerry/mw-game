//! 迁移作用域、载荷定义、单步迁移接口与注册表。

use crate::MigrateError;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn normalize_domain(domain: &str) -> String {
    domain.replace(':', "-")
}

fn normalize_scope(scope: &Scope) -> Scope {
    match scope {
        Scope::State(domain) => Scope::State(normalize_domain(domain)),
        other => other.clone(),
    }
}
/// 迁移步骤与版本探测的作用域。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Scope {
    /// 世界元数据 `world.txt`。
    Meta,
    /// 地形区域文件。
    Region,
    /// 指定名称的状态域。
    State(String),
}
/// 单个地形区域文件内的一条区域记录。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionEntry {
    /// 区域记录的固定 64 位三维网格坐标。
    pub pos: [mw_coord::Coord; 3],
    /// 该区域的原始字节载荷。
    pub data: Vec<u8>,
}
/// 传给迁移步骤的解码后载荷。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Payload {
    /// 世界元数据文本。
    Meta(String),
    /// 区域记录列表。
    Region(Vec<RegionEntry>),
    /// 状态域字节内容。
    State(Vec<u8>),
}
/// 执行单步迁移时提供的只读上下文。
pub struct Context<'a> {
    /// 迁移开始前读取的世界元数据原始文本。
    pub meta_text: &'a str,
}
/// 单步格式迁移接口，负责将指定作用域从 `from` 升级到 `from + 1`。
pub trait Migration: Send {
    /// 该迁移步骤适用的作用域。
    fn scope(&self) -> Scope;
    /// 该迁移步骤接受的起始版本号。
    fn from(&self) -> u32;
    /// 将 `from` 版本的载荷转换为 `from + 1` 版本的载荷。
    fn apply(&self, input: Payload, cx: &Context) -> Result<Payload, MigrateError>;
}
/// 按 `(作用域, 起始版本)` 索引的迁移步骤注册表。
#[derive(Default)]
pub struct Registry {
    steps: BTreeMap<(Scope, u32), Box<dyn Migration>>,
}
impl Registry {
    /// 创建空的迁移注册表。
    pub fn new() -> Self {
        Self::default()
    }
    /// 注册一个迁移步骤；起始版本为 `u32::MAX` 或与已有步骤重复时返回错误。
    pub fn add(&mut self, m: Box<dyn Migration>) -> Result<(), MigrateError> {
        if m.from() == u32::MAX {
            return Err(MigrateError::BadOutput);
        }
        let key = (normalize_scope(&m.scope()), m.from());
        if self.steps.contains_key(&key) {
            return Err(MigrateError::Duplicate);
        }
        self.steps.insert(key, m);
        Ok(())
    }
    /// Modules may register in any order. Require a complete path before any write.
    pub fn plan(
        &self,
        scope: &Scope,
        from: u32,
        to: u32,
    ) -> Result<Vec<&dyn Migration>, MigrateError> {
        let gap = |at| MigrateError::NoPath {
            scope: scope.clone(),
            at,
        };
        if from > to {
            return Err(gap(from));
        }
        let key_scope = normalize_scope(scope);
        let mut steps = Vec::new();
        for at in from..to {
            let step = self
                .steps
                .get(&(key_scope.clone(), at))
                .ok_or_else(|| gap(at))?;
            steps.push(step.as_ref());
        }
        Ok(steps)
    }
}
/// 返回默认迁移注册表（当前无内置迁移步骤）。
pub fn builtin() -> Registry {
    Registry::default()
}

/// 在元数据 `names` 表中批量重命名方块并递增版本号的迁移步骤。
pub struct RenameBlocks {
    /// 接受的元数据起始版本号。
    pub from: u32,
    /// `(旧方块名, 新方块名)` 重命名映射列表。
    pub renames: Vec<(String, String)>,
}
impl Migration for RenameBlocks {
    fn from(&self) -> u32 {
        self.from
    }
    fn scope(&self) -> Scope {
        Scope::Meta
    }
    fn apply(&self, input: Payload, _: &Context) -> Result<Payload, MigrateError> {
        let bad = || MigrateError::BadOutput;
        let Payload::Meta(text) = input else {
            return Err(bad());
        };
        let mut lines = text.split_inclusive('\n');
        let first = lines.next().ok_or_else(bad)?;
        if crate::codec::meta_version(&text) != Some(self.from) {
            return Err(bad());
        }
        let newline = if first.ends_with("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        let mut out = format!(
            "mw-world-save {}{newline}",
            self.from.checked_add(1).ok_or_else(bad)?
        );
        let mut remaining = 0;
        let mut seen = BTreeSet::new();
        for line in lines {
            let value = line.trim_end_matches(['\r', '\n']);
            if remaining > 0 {
                remaining -= 1;
                let final_name =
                    if let Some((_, to)) = self.renames.iter().find(|(name, _)| name == value) {
                        if to.is_empty() || to.contains(['\r', '\n']) {
                            return Err(bad());
                        }
                        to.as_str()
                    } else {
                        value
                    };
                if !seen.insert(final_name.to_owned()) {
                    return Err(bad());
                }
                out.push_str(final_name);
                out.push_str(&line[value.len()..]);
                continue;
            } else if let Some(count) = value.strip_prefix("names ") {
                remaining = count.trim().parse::<usize>().map_err(|_| bad())?;
                seen.clear();
            }
            out.push_str(line);
        }
        if remaining > 0 {
            return Err(bad());
        }
        Ok(Payload::Meta(out))
    }
}
