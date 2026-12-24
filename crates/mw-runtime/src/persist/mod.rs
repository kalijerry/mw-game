//! 世界与系统状态持久化。各系统独立编解码并通过版本迁移升级，未启用模块域与休眠玩法包原样保留。

mod codec;
mod paged;
mod restore;
mod slots;

use crate::module::{MissingPackPolicy, PackError, PackPlan};
use crate::world::World;
use codec::{decode_meta, encode_domain, CommitNode};
use mw_save::StateStore;
use restore::restore_domain;
use std::collections::{BTreeMap, BTreeSet};
mod load_world_inner_ops;
use load_world_inner_ops::load_world_inner;

/// 存取世界状态失败的原因。
#[derive(Debug, PartialEq, Eq)]
pub enum SaveError {
    /// 底层存储读取或写入失败。
    Store(String),
    /// 运行时元数据格式损坏或无法识别。
    Format(String),
    /// 存档域版本高于当前代码支持的版本。
    FutureVersion {
        /// 出错的存档域名。
        domain: String,
        /// 存档中记录的版本号。
        found: u32,
        /// 当前代码支持的版本号。
        current: u32,
    },
    /// 版本迁移路径缺失或转换失败。
    Migration {
        /// 出错的存档域名。
        domain: String,
        /// 失败原因。
        reason: String,
    },
    /// 仍有未读事件，而事件无法序列化；只在安全边界存档时返回。
    PendingEvents {
        /// 仍在保留期内的事件数。
        count: usize,
    },
    /// 系统还原业务状态失败。
    Restore {
        /// 出错的存档域名。
        domain: String,
        /// 失败原因。
        reason: String,
    },
    /// 存档中的玩法包记录与当前装配计划不兼容或缺少必需包。
    Pack(PackError),
}

impl From<mw_save::SaveError> for SaveError {
    fn from(e: mw_save::SaveError) -> Self {
        Self::Store(e.to_string())
    }
}

/// 读档完成后返回的状态摘要。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoadReport {
    /// 存档中存在但本次未启用的模块域，磁盘字节保持原样。
    pub kept_domains: Vec<String>,
    /// 存档中记录但本次未装配的休眠玩法包标识（升序）。
    pub dormant_packs: Vec<String>,
}

/// 在装配注册表之前只读提取旧世界的包版本，沿用与完整读档相同的格式校验。
pub fn read_saved_packs(
    store: &mut dyn StateStore,
) -> Result<Option<crate::SavedPacks>, SaveError> {
    store
        .read_state(codec::META_DOMAIN)?
        .map(|bytes| decode_meta(&bytes).map(|meta| meta.saved_packs))
        .transpose()
}

pub(crate) fn save_world(world: &World, store: &mut dyn StateStore) -> Result<(), SaveError> {
    // 元数据损坏或版本过新时不能让之后每次存档都失败：把坏文件隔离，从槽 0 重新开始。
    let prev = match store.read_state(codec::META_DOMAIN)? {
        Some(bytes) => match decode_meta(&bytes) {
            Ok(meta) => Some(meta),
            Err(_) => {
                store.write_state(codec::QUARANTINE_DOMAIN, &bytes)?;
                None
            }
        },
        None => None,
    };

    // 旧编号只增不改：存档表（含停用模块）加上本次新名称，新名称追加在尾部。
    let tables = world
        .registry
        .merge_into(&world.persisted_tables)
        .map_err(|e| SaveError::Format(format!("名称表合并失败，{e:?}")))?;
    let slots = crate::NameRemap::build(&tables, &world.registry);
    // 存储保证每次提交是不可变的一代时，原子性由它负责，运行时域固定写主槽，不再来回换名。
    let fixed_slot = store.immutable_generations();
    let mut nodes = BTreeMap::new();
    let mut staged = Vec::new();
    let mut paged_nodes = Vec::new();
    for batch in &world.batches {
        for node in &batch.nodes {
            let slot = if fixed_slot {
                0
            } else {
                slots::next_slot(prev.as_ref(), node.name)
            };
            // 分页系统在下面的分组里逐页写出，校验和随后补上。
            let checksum = if fixed_slot && node.system.paged().is_some() {
                paged_nodes.push(node);
                0
            } else {
                let encoded = encode_domain(node, &slots);
                let checksum = slots::fnv1a64(&encoded);
                staged.push((slots::slot_key(node.name, slot), encoded));
                checksum
            };
            nodes.insert(
                node.name.to_owned(),
                CommitNode {
                    revision: node.revision,
                    due: node.due,
                    slot,
                    checksum,
                },
            );
        }
    }

    for (domain, &(revision, due)) in &world.kept_domains {
        let (slot, checksum) = slots::kept_slot_and_checksum(prev.as_ref(), domain, store)?;
        nodes.insert(
            domain.clone(),
            CommitNode {
                revision,
                due,
                slot,
                checksum,
            },
        );
    }

    paged::commit(world, store, &tables, &slots, nodes, staged, paged_nodes)?;
    if fixed_slot {
        // 提交点已经落下，旧布局遗留的备用槽位不再被元数据引用，回收失败不影响存档。
        for batch in &world.batches {
            for node in &batch.nodes {
                let _ = store.remove_state(&slots::slot_key(node.name, 1));
            }
        }
        for name in world.kept_domains.keys() {
            let _ = store.remove_state(&slots::slot_key(name, 1));
        }
    }
    Ok(())
}

pub(crate) fn load_world(
    world: &mut World,
    store: &mut dyn StateStore,
) -> Result<LoadReport, SaveError> {
    let plan = world.pack_plan.clone();
    load_world_inner(world, store, plan.as_ref(), MissingPackPolicy::KeepDormant)
}

pub(crate) fn load_world_with_policy(
    world: &mut World,
    store: &mut dyn StateStore,
    plan: &PackPlan,
    policy: MissingPackPolicy,
) -> Result<LoadReport, SaveError> {
    load_world_inner(world, store, Some(plan), policy)
}
