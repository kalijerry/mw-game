//! 权威宿主可使用的独立数据包检查与内存发布。
//!
//! 调用方提供完整批次与已分类的条目。各类别目前共用 JSON 对象格式检查，
//! 已发布的值是惰性数据，具体玩法字段与引用由未来的消费端校验。

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{ensure, Context, Result};
use mw_cheats::datapack::deps::{parse_manifest_text, resolve_load_order, PackDeps};
use mw_cheats::datapack::tx::{ConflictPolicy, PackSummary, ReloadPlan, ReloadTransaction};
use mw_cheats::datapack::{
    DataPack, DataPackError, PackOrder, PackSnapshot, ReloadReport, ReloadableRegistry,
    CURRENT_PACK_FORMAT,
};
use serde_json::{Map, Value};

pub use mw_cheats::datapack::{DataPackEntry, ResourceCategory};

/// 宿主提供的一份清单及其归属的全部原始资源。
pub struct DataPackInput<'a> {
    /// 由现有数据包格式定义的 key = value 清单。
    pub manifest: &'a str,
    /// 已分配分类和标识的资源，负载为 JSON 对象文本。
    pub entries: &'a [DataPackEntry],
}

/// 独立检查完整批次，返回相对于空注册表的重载计划。
///
/// 清单、依赖与内容走和正式发布相同的校验路径。检查结果仅在临时注册表内生成。
pub fn check_data_packs(batch: &[DataPackInput<'_>]) -> Result<ReloadPlan> {
    let (plan, _) = DataPackStore::default().reload(batch)?;
    Ok(plan)
}

/// 由同一个权威宿主持有的当前数据包快照及摘要，初始代次为 0。
pub struct DataPackStore {
    registry: ReloadableRegistry<Map<String, Value>>,
    summaries: BTreeMap<String, PackSummary>,
}

impl Default for DataPackStore {
    fn default() -> Self {
        Self {
            registry: ReloadableRegistry::new(CURRENT_PACK_FORMAT),
            summaries: BTreeMap::new(),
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

    /// 以完整批次替换当前数据，返回执行计划和发布报告。
    ///
    /// 依赖先加载，后加载的包可覆盖同分类同名条目。空批次清空快照。
    /// 任何错误都会保留旧快照、摘要及代次。
    pub fn reload(&mut self, batch: &[DataPackInput<'_>]) -> Result<(ReloadPlan, ReloadReport)> {
        let (packs, order) = prepare_batch(batch)?;
        let mut tx = ReloadTransaction::plan(
            &self.registry,
            &self.summaries,
            &order,
            &packs,
            ConflictPolicy::AllowOverride,
        )?;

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
        Ok((plan, report))
    }
}

fn prepare_batch(batch: &[DataPackInput<'_>]) -> Result<(Vec<DataPack>, PackOrder)> {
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
        packs.push(DataPack {
            manifest,
            entries: input.entries.to_vec(),
        });
    }

    let order = PackOrder::new(resolve_load_order(&deps, &enabled)?);
    Ok((packs, order))
}

fn parse_resource(payload: &str) -> Result<Map<String, Value>, String> {
    match serde_json::from_str(payload).map_err(|err| err.to_string())? {
        Value::Object(fields) => Ok(fields),
        _ => Err("expected a JSON object".into()),
    }
}
