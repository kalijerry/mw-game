//! 权威宿主可使用的独立数据包检查、目录读取与内存发布。
//!
//! 调用方提供数据包根目录，或直接提供完整批次与已分类的条目。
//! 各类别共用 JSON 对象格式检查，配方还校验对宿主物品表的引用。

mod directory;
mod landscapes;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{ensure, Context, Result};
use mw_cheats::datapack::deps::{parse_manifest_text, resolve_load_order, PackDeps};
use mw_cheats::datapack::tx::{ConflictPolicy, PackSummary, ReloadPlan, ReloadTransaction};
use mw_cheats::datapack::{
    DataPack, DataPackError, PackOrder, PackSnapshot, ReloadReport, ReloadableRegistry,
    CURRENT_PACK_FORMAT,
};
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_worldgen::landscape::Definition;
use serde_json::{Map, Value};

pub use landscapes::{discover, discover_default};
pub use mw_cheats::datapack::{DataPackEntry, ResourceCategory};

/// 宿主提供的一份清单及其归属的全部原始资源。
pub struct DataPackInput<'a> {
    /// 由现有数据包格式定义的 key = value 清单。
    pub manifest: &'a str,
    /// 已分配分类和标识的资源，负载为 JSON 对象文本。
    /// 配方资源沿用 [`RecipeRegistry::from_json`] 的独立配方表格式。
    pub entries: &'a [DataPackEntry],
}

/// 独立检查完整批次，返回相对于空注册表的重载计划。
///
/// 清单、依赖与内容走和正式发布相同的校验路径。检查结果仅在临时注册表内生成。
pub fn check_data_packs(batch: &[DataPackInput<'_>], items: &ItemRegistry) -> Result<ReloadPlan> {
    let (plan, _) = DataPackStore::default().reload(batch, items)?;
    Ok(plan)
}

/// 从宿主选定的根目录读取并检查完整的数据包批次。
///
/// 根目录必须已存在，每个直接子目录是一份包，包含 UTF-8 的 `pack.txt` 清单
/// 和零个或多个按 [`ResourceCategory::word`] 命名的分类目录。包 ID 取自清单，
/// 根目录及包目录仅接受上述结构。
/// 分类目录可嵌套，UTF-8 的 `.json` 文件以分类相对路径去掉后缀并用 `/`
/// 分隔作为条目 ID，例如 `recipes/parts/gear.json` 的 ID 为 `parts/gear`。
///
/// 同级路径按名称排序。读取或格式错误、符号链接、重解析点和特殊文件会拒绝
/// 该批次。已存在的空根目录表示空批次，缺失的根目录会报错。调用方应在读取
/// 完成前保持根路径及目录树稳定。
pub fn check_data_pack_directory(root: &Path, items: &ItemRegistry) -> Result<ReloadPlan> {
    let (plan, _) = DataPackStore::default().reload_directory(root, items)?;
    Ok(plan)
}

/// 由同一个权威宿主持有的当前数据包快照及摘要，初始代次为 0。
pub struct DataPackStore {
    registry: ReloadableRegistry<Map<String, Value>>,
    summaries: BTreeMap<String, PackSummary>,
    landscapes: Vec<Definition>,
}

impl Default for DataPackStore {
    fn default() -> Self {
        Self {
            registry: ReloadableRegistry::new(CURRENT_PACK_FORMAT),
            summaries: BTreeMap::new(),
            landscapes: Vec::new(),
        }
    }
}

impl DataPackStore {
    /// 当前生效的完整快照，可按分类和条目标识查询。
    #[must_use]
    pub fn snapshot(&self) -> &PackSnapshot<Map<String, Value>> {
        self.registry.snapshot()
    }

    /// 同一发布批次的包摘要，包括禁用包的清单信息。
    #[must_use]
    pub fn summaries(&self) -> &BTreeMap<String, PackSummary> {
        &self.summaries
    }

    /// 本代可用于新建世界的完整预设。运行中的世界持有独立的定义副本。
    #[must_use]
    pub fn landscapes(&self) -> &[Definition] {
        &self.landscapes
    }

    /// 读取目录中的完整批次并原子替换当前数据。
    ///
    /// 目录约定见 [`check_data_pack_directory`]。读取、检查或发布失败保留当前
    /// 快照、摘要及代次。已存在的空根目录会清空快照。
    pub fn reload_directory(
        &mut self,
        root: &Path,
        items: &ItemRegistry,
    ) -> Result<(ReloadPlan, ReloadReport)> {
        directory::with_batch(root, |batch, sources| {
            self.reload_batch(batch, items, sources)
        })
    }

    /// 以完整批次替换当前数据，返回执行计划和发布报告。
    ///
    /// 依赖先加载，后加载的包可覆盖同分类同名条目。空批次清空快照。
    /// 批次中的配方以调用方提供的物品表校验，包括禁用和将被覆盖的条目。
    /// 任何错误都会保留旧快照、摘要及代次。
    pub fn reload(
        &mut self,
        batch: &[DataPackInput<'_>],
        items: &ItemRegistry,
    ) -> Result<(ReloadPlan, ReloadReport)> {
        self.reload_batch(batch, items, &[])
    }

    fn reload_batch(
        &mut self,
        batch: &[DataPackInput<'_>],
        items: &ItemRegistry,
        sources: &[&Path],
    ) -> Result<(ReloadPlan, ReloadReport)> {
        let (packs, order, deps) = prepare_batch(batch)?;
        let mut tx = ReloadTransaction::plan(
            &self.registry,
            &self.summaries,
            &order,
            &packs,
            ConflictPolicy::AllowOverride,
        )?;

        validate_recipes(&packs, items, sources)?;
        let landscapes = landscapes::compile(&packs, &order, &deps)?;

        // 禁用包不进快照，仍需检查其内容，以便检查结果覆盖提交的整批资源。
        for pack in packs.iter().filter(|pack| !pack.manifest.enabled) {
            for entry in &pack.entries {
                parse_resource(&entry.payload).map_err(|reason| DataPackError::ParseFailed {
                    pack_id: pack.manifest.id.clone(),
                    category: entry.category,
                    entry_id: entry.id.clone(),
                    reason,
                })?;
            }
        }

        let plan = tx.plan_info().clone();
        let summaries = tx.new_summaries().clone();
        let report = tx.commit(&mut self.registry, &order, &packs, |_, _, payload| {
            parse_resource(payload)
        })?;
        self.summaries = summaries;
        self.landscapes = landscapes;
        Ok((plan, report))
    }
}

fn prepare_batch(batch: &[DataPackInput<'_>]) -> Result<(Vec<DataPack>, PackOrder, Vec<PackDeps>)> {
    let mut packs = Vec::with_capacity(batch.len());
    let mut deps = Vec::with_capacity(batch.len());
    let mut enabled = BTreeSet::new();

    for (index, input) in batch.iter().enumerate() {
        let parsed = parse_manifest_text(input.manifest, CURRENT_PACK_FORMAT)
            .with_context(|| format!("data pack manifest {}", index + 1))?;
        let manifest = parsed.manifest;
        let mut entries = BTreeSet::new();
        for entry in input.entries {
            ensure!(
                entries.insert((entry.category, entry.id.as_str())),
                "pack '{}' contains duplicate entry {}/{}",
                manifest.id,
                entry.category.word(),
                entry.id
            );
        }
        if manifest.enabled {
            enabled.insert(manifest.id.clone());
        }
        deps.push(PackDeps {
            pack_id: manifest.id.clone(),
            requires: parsed.requires,
        });
        let mut entries = input.entries.to_vec();
        for entry in &mut entries {
            if entry.category == ResourceCategory::WorldgenOverrides {
                ensure!(
                    !entry.id.contains(':'),
                    "{}/worldgen_overrides/{}.json: id 必须是包内相对路径",
                    manifest.id,
                    entry.id
                );
                entry.id = format!("{}:{}", manifest.id, entry.id);
            }
        }
        packs.push(DataPack { manifest, entries });
    }

    let order = PackOrder::new(resolve_load_order(&deps, &enabled).context("pack.txt id/depends")?);
    Ok((packs, order, deps))
}

fn validate_recipes(packs: &[DataPack], items: &ItemRegistry, sources: &[&Path]) -> Result<()> {
    for (index, pack) in packs.iter().enumerate() {
        for entry in pack
            .entries
            .iter()
            .filter(|entry| entry.category == ResourceCategory::Recipes)
        {
            RecipeRegistry::from_json(items, &entry.payload).map_err(|err| {
                let reason = match sources.get(index) {
                    Some(dir) => {
                        let path = dir
                            .join(entry.category.word())
                            .join(format!("{}.json", entry.id));
                        format!("{}: {err}", path.display())
                    }
                    None => err.to_string(),
                };
                DataPackError::ParseFailed {
                    pack_id: pack.manifest.id.clone(),
                    category: entry.category,
                    entry_id: entry.id.clone(),
                    reason,
                }
            })?;
        }
    }
    Ok(())
}

fn parse_resource(payload: &str) -> Result<Map<String, Value>, String> {
    match serde_json::from_str(payload).map_err(|err| err.to_string())? {
        Value::Object(fields) => Ok(fields),
        _ => Err("expected a JSON object".into()),
    }
}
