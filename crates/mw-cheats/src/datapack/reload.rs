//! 数据包事务化 `/reload` 状态机与只读快照。
//!
//! 每次重载均在临时候选集合中完成全部校验、叠加与解析；
//! 任一条目失败即整体回滚，运行中快照与 `generation` 保持不变。

use std::collections::BTreeMap;

use super::{validate_entry_id, DataPack, DataPackError, PackOrder, ResourceCategory};

/// 快照中已解析并标注来源的数据包条目。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadedEntry<T> {
    /// 最终胜出（最高优先级）的来源数据包 ID。
    pub pack_id: String,
    /// 解析后的条目值。
    pub value: T,
}

/// 一次成功重载后生成的不可变版本快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackSnapshot<T> {
    /// 快照代次（初始为 `0`，每次成功切换递增 `1`）。
    pub generation: u64,
    /// 生效的数据包 ID 列表（按加载顺序，从低优先级到高优先级）。
    pub active_packs: Vec<String>,
    /// 叠加完成后的条目映射：`(分类, 条目 ID) -> 来源包与解析值`。
    pub entries: BTreeMap<(ResourceCategory, String), LoadedEntry<T>>,
}

impl<T> Default for PackSnapshot<T> {
    fn default() -> Self {
        Self {
            generation: 0,
            active_packs: Vec::new(),
            entries: BTreeMap::new(),
        }
    }
}

/// 单次 `/reload` 成功后的摘要报告。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReloadReport {
    /// 切换后的新代次。
    pub generation: u64,
    /// 生效的数据包 ID 列表（低 -> 高优先级）。
    pub active_packs: Vec<String>,
    /// 因禁用而跳过的数据包 ID 列表（按字典序）。
    pub skipped_packs: Vec<String>,
    /// 最终快照中的条目总数。
    pub entry_count: usize,
    /// 本次叠加发生的同名条目覆盖次数。
    pub override_count: usize,
}

/// 支持事务化 `/reload` 与失败回滚的内存注册表。
#[derive(Clone, Debug)]
pub struct ReloadableRegistry<T> {
    expected_format: u32,
    active: PackSnapshot<T>,
}

impl<T> ReloadableRegistry<T> {
    /// 创建初始代次为 `0` 的空注册表。
    #[must_use]
    pub fn new(expected_format: u32) -> Self {
        Self {
            expected_format,
            active: PackSnapshot::default(),
        }
    }

    /// 返回当前生效快照的代次。
    #[must_use]
    pub fn generation(&self) -> u64 {
        self.active.generation
    }

    /// 返回该注册表要求的数据包清单格式版本号。
    #[must_use]
    pub fn expected_format(&self) -> u32 {
        self.expected_format
    }

    /// 返回当前生效的完整只读快照。
    #[must_use]
    pub fn snapshot(&self) -> &PackSnapshot<T> {
        &self.active
    }

    /// 返回当前生效的数据包 ID 列表（低 -> 高优先级）。
    #[must_use]
    pub fn active_packs(&self) -> &[String] {
        &self.active.active_packs
    }

    /// 查询当前生效快照中的指定条目。
    #[must_use]
    pub fn get(&self, category: ResourceCategory, id: &str) -> Option<&LoadedEntry<T>> {
        self.active.entries.get(&(category, id.to_owned()))
    }

    /// 列出指定分类下全部已生效条目（按条目 ID 字典序）。
    #[must_use]
    pub fn category_entries(&self, category: ResourceCategory) -> Vec<(&str, &LoadedEntry<T>)> {
        self.active
            .entries
            .iter()
            .filter(|((cat, _), _)| *cat == category)
            .map(|((_, id), entry)| (id.as_str(), entry))
            .collect()
    }

    /// 事务化执行一次重载：先在候选集合完成全部校验与解析，全部通过后原子切换并递增 `generation`。
    ///
    /// 若任一清单、标识符、分类声明或条目解析失败，返回错误且保留旧快照与原 `generation`。
    pub fn reload<F>(
        &mut self,
        order: &PackOrder,
        packs: &[DataPack],
        mut parse_entry: F,
    ) -> Result<ReloadReport, DataPackError>
    where
        F: FnMut(ResourceCategory, &str, &str) -> Result<T, String>,
    {
        let ordered = order.resolve(packs, self.expected_format)?;
        let mut skipped_packs: Vec<String> = packs
            .iter()
            .filter(|p| !p.manifest.enabled)
            .map(|p| p.manifest.id.clone())
            .collect();
        skipped_packs.sort();

        let mut candidate: BTreeMap<(ResourceCategory, String), LoadedEntry<T>> = BTreeMap::new();
        let mut active_packs = Vec::with_capacity(ordered.len());
        let mut override_count = 0usize;

        for pack in ordered {
            active_packs.push(pack.manifest.id.clone());
            for entry in &pack.entries {
                validate_entry_id(&entry.id)?;
                if !pack.manifest.categories.contains(&entry.category) {
                    return Err(DataPackError::UndeclaredCategory {
                        pack_id: pack.manifest.id.clone(),
                        category: entry.category,
                    });
                }
                let value =
                    parse_entry(entry.category, &entry.id, &entry.payload).map_err(|reason| {
                        DataPackError::ParseFailed {
                            pack_id: pack.manifest.id.clone(),
                            category: entry.category,
                            entry_id: entry.id.clone(),
                            reason,
                        }
                    })?;
                let key = (entry.category, entry.id.clone());
                let loaded = LoadedEntry {
                    pack_id: pack.manifest.id.clone(),
                    value,
                };
                if candidate.insert(key, loaded).is_some() {
                    override_count += 1;
                }
            }
        }

        let generation = self.active.generation + 1;
        let entry_count = candidate.len();
        self.active = PackSnapshot {
            generation,
            active_packs: active_packs.clone(),
            entries: candidate,
        };

        Ok(ReloadReport {
            generation,
            active_packs,
            skipped_packs,
            entry_count,
            override_count,
        })
    }
}
