//! 数据包依赖拓扑排序、缺失/禁用依赖拦截、环路检测与清单文本解析校验。
//!
//! 全部数据结构采用 `BTreeMap`/`BTreeSet`，保证任意输入顺序下产生一致的
//! 拓扑加载顺序与错误报告，不引入额外外部依赖。

mod manifest_text;

pub use manifest_text::{parse_manifest_text, ParsedManifest};

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use super::{
    validate_pack_id, DataPack, DataPackError, PackOrder, ReloadReport, ReloadableRegistry,
    ResourceCategory,
};

/// 单个数据包声明的依赖集合。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackDeps {
    /// 数据包唯一标识符。
    pub pack_id: String,
    /// 该包依赖的前置数据包 ID 集合（自动去重并按字典序排列）。
    pub requires: BTreeSet<String>,
}

impl PackDeps {
    /// 构造数据包依赖声明。
    #[must_use]
    pub fn new(
        pack_id: impl Into<String>,
        requires: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self {
            pack_id: pack_id.into(),
            requires: requires.into_iter().map(Into::into).collect(),
        }
    }
}

/// 依赖解析与清单文本校验错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DepError {
    /// 数据包或依赖标识符不合法。
    InvalidPackId(String),
    /// 存在重复的数据包声明。
    DuplicatePackId(String),
    /// 启用包声明的前置依赖不存在。
    MissingDependency {
        /// 声明依赖的包 ID。
        pack_id: String,
        /// 缺失的前置包 ID。
        missing: String,
    },
    /// 启用包声明的前置依赖存在但未启用。
    DisabledDependency {
        /// 声明依赖的包 ID。
        pack_id: String,
        /// 被禁用的前置包 ID。
        dependency: String,
    },
    /// 启用包之间存在循环依赖（首尾相同，按最小节点起始的确定性路径）。
    CycleDetected {
        /// 环路节点序列，例如 `["a", "b", "a"]`。
        cycle: Vec<String>,
    },
    /// 清单文本解析或字段校验失败。
    ManifestParse {
        /// 出错行号（1-based；0 表示整体缺失必需字段）。
        line: usize,
        /// 错误原因说明。
        reason: String,
    },
    /// 底层数据包校验或重载错误。
    DataPack(DataPackError),
}

impl From<DataPackError> for DepError {
    fn from(err: DataPackError) -> Self {
        Self::DataPack(err)
    }
}

impl fmt::Display for DepError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPackId(id) => write!(f, "invalid pack id: {id}"),
            Self::DuplicatePackId(id) => write!(f, "duplicate pack id: {id}"),
            Self::MissingDependency { pack_id, missing } => {
                write!(f, "pack '{pack_id}' requires missing pack '{missing}'")
            }
            Self::DisabledDependency {
                pack_id,
                dependency,
            } => write!(f, "pack '{pack_id}' requires disabled pack '{dependency}'"),
            Self::CycleDetected { cycle } => {
                write!(f, "dependency cycle detected: {}", cycle.join(" -> "))
            }
            Self::ManifestParse { line, reason } => {
                write!(f, "manifest parse error at line {line}: {reason}")
            }
            Self::DataPack(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for DepError {}

pub(super) fn check_id(id: &str) -> Result<(), DepError> {
    validate_pack_id(id).map_err(|_| DepError::InvalidPackId(id.to_owned()))
}

/// 基于 `BTreeMap`/`BTreeSet` 的确定性 Kahn 拓扑排序（前置在前，同层字典序破平）。
///
/// 禁用包不参与加载顺序与环路检测，但若被启用包依赖会返回 `DisabledDependency`。
pub fn resolve_load_order(
    specs: &[PackDeps],
    enabled: &BTreeSet<String>,
) -> Result<Vec<String>, DepError> {
    let mut all: BTreeMap<&str, &PackDeps> = BTreeMap::new();
    for spec in specs {
        check_id(&spec.pack_id)?;
        for dep in &spec.requires {
            check_id(dep)?;
        }
        if all.insert(spec.pack_id.as_str(), spec).is_some() {
            return Err(DepError::DuplicatePackId(spec.pack_id.clone()));
        }
    }
    let active: BTreeMap<&str, &PackDeps> = all
        .iter()
        .filter(|(id, _)| enabled.contains(**id))
        .map(|(&id, &s)| (id, s))
        .collect();
    let mut in_deg: BTreeMap<&str, usize> = active.keys().map(|&id| (id, 0)).collect();
    let mut children: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (&pack_id, spec) in &active {
        for dep in &spec.requires {
            let d = dep.as_str();
            if !all.contains_key(d) {
                return Err(DepError::MissingDependency {
                    pack_id: pack_id.to_owned(),
                    missing: dep.clone(),
                });
            }
            if !active.contains_key(d) {
                return Err(DepError::DisabledDependency {
                    pack_id: pack_id.to_owned(),
                    dependency: dep.clone(),
                });
            }
            if children.entry(d).or_default().insert(pack_id) {
                *in_deg.entry(pack_id).or_default() += 1;
            }
        }
    }
    let mut ready: BTreeSet<&str> = in_deg
        .iter()
        .filter_map(|(&id, &d)| (d == 0).then_some(id))
        .collect();
    let mut ordered = Vec::with_capacity(active.len());
    while let Some(node) = ready.pop_first() {
        ordered.push(node.to_owned());
        for &child in children.get(node).into_iter().flatten() {
            let deg = in_deg.entry(child).or_default();
            *deg -= 1;
            if *deg == 0 {
                ready.insert(child);
            }
        }
    }
    if ordered.len() != active.len() {
        let rem: BTreeSet<&str> = in_deg
            .iter()
            .filter_map(|(&id, &d)| (d > 0).then_some(id))
            .collect();
        return Err(DepError::CycleDetected {
            cycle: find_cycle(&active, &rem),
        });
    }
    Ok(ordered)
}

fn find_cycle(active: &BTreeMap<&str, &PackDeps>, rem: &BTreeSet<&str>) -> Vec<String> {
    let (mut done, mut stack) = (BTreeSet::new(), Vec::new());
    for &start in rem {
        if !done.contains(start) {
            if let Some(c) = dfs_cycle(start, active, rem, &mut done, &mut stack) {
                return c;
            }
        }
    }
    rem.iter().map(|&id| id.to_owned()).collect()
}

fn dfs_cycle<'a>(
    node: &'a str,
    active: &BTreeMap<&'a str, &'a PackDeps>,
    rem: &BTreeSet<&'a str>,
    done: &mut BTreeSet<&'a str>,
    stack: &mut Vec<&'a str>,
) -> Option<Vec<String>> {
    stack.push(node);
    for dep in active.get(node).into_iter().flat_map(|s| &s.requires) {
        let d = dep.as_str();
        if !rem.contains(d) {
            continue;
        }
        if let Some(pos) = stack.iter().position(|&s| s == d) {
            return Some(
                stack[pos..]
                    .iter()
                    .chain([&d])
                    .map(|&s| s.to_owned())
                    .collect(),
            );
        }
        if !done.contains(d) {
            if let Some(c) = dfs_cycle(d, active, rem, done, stack) {
                return Some(c);
            }
        }
    }
    stack.pop();
    done.insert(node);
    None
}

/// 结合依赖拓扑排序执行事务化 `/reload`；依赖校验失败时不会改动现有快照。
pub fn reload_with_deps<T, F>(
    registry: &mut ReloadableRegistry<T>,
    packs: &[DataPack],
    deps: &[PackDeps],
    parse_entry: F,
) -> Result<ReloadReport, DepError>
where
    F: FnMut(ResourceCategory, &str, &str) -> Result<T, String>,
{
    let mut dep_map: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for spec in deps {
        if dep_map
            .insert(spec.pack_id.as_str(), spec.requires.clone())
            .is_some()
        {
            return Err(DepError::DuplicatePackId(spec.pack_id.clone()));
        }
    }
    let (mut known, mut enabled, mut combined) = (
        BTreeSet::new(),
        BTreeSet::new(),
        Vec::with_capacity(packs.len()),
    );
    for pack in packs {
        let id = pack.manifest.id.as_str();
        if !known.insert(id) {
            return Err(DepError::DuplicatePackId(pack.manifest.id.clone()));
        }
        if pack.manifest.enabled {
            enabled.insert(pack.manifest.id.clone());
        }
        combined.push(PackDeps {
            pack_id: pack.manifest.id.clone(),
            requires: dep_map.remove(id).unwrap_or_default(),
        });
    }
    let order = PackOrder::new(resolve_load_order(&combined, &enabled)?);
    Ok(registry.reload(&order, packs, parse_entry)?)
}
