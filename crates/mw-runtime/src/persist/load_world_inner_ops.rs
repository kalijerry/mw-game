//! 从 `persist` 拆出：`load_world_inner`。

use super::*;

pub(super) fn load_world_inner(
    world: &mut World,
    store: &mut dyn StateStore,
    plan: Option<&PackPlan>,
    policy: MissingPackPolicy,
) -> Result<LoadReport, SaveError> {
    let Some(meta_bytes) = store.read_state(codec::META_DOMAIN)? else {
        return Ok(LoadReport::default());
    };
    let meta = decode_meta(&meta_bytes)?;
    let dormant_packs = match plan {
        Some(active_plan) => meta
            .saved_packs
            .verify_against(active_plan, policy)
            .map_err(SaveError::Pack)?,
        None => Vec::new(),
    };
    let remap = crate::NameRemap::build(&meta.tables, &world.registry);

    let mut active = BTreeSet::new();
    let mut staged = Vec::new();
    let mut kept_nodes = Vec::new();
    let mut ledgers = BTreeMap::new();
    for (b_idx, batch) in world.batches.iter().enumerate() {
        for (n_idx, node) in batch.nodes.iter().enumerate() {
            active.insert(node.name.to_owned());
            // 只有元数据声明过的域才属于此存档。另一个世界留下的同名文件不能生效。
            if !meta.known_domains.contains(node.name) {
                kept_nodes.push((b_idx, n_idx));
                continue;
            }
            let node_meta = meta
                .nodes
                .get(node.name)
                .ok_or_else(|| SaveError::Format(format!("缺少系统 {} 的调度记录", node.name)))?;
            let key = slots::slot_key(node.name, node_meta.slot);
            let bytes = store.read_state(&key)?.ok_or_else(|| SaveError::Restore {
                domain: node.name.into(),
                reason: "元数据声明的存档域缺失".into(),
            })?;
            if let Some(expected) = node_meta.checksum {
                let actual = slots::fnv1a64(&bytes);
                if actual != expected {
                    return Err(SaveError::Restore {
                        domain: node.name.into(),
                        reason: format!(
                            "存档域校验和不符，期望 {expected:#018x}，实际 {actual:#018x}"
                        ),
                    });
                }
            }
            let restored = if mw_save::paged::is_page_directory(&bytes) {
                let (system, ledger) = paged::restore_node(node, &key, &bytes, &remap, store)?;
                ledgers.insert(node.name, ledger);
                system
            } else {
                restore_domain(node, &bytes, &world.migrations, &remap)?
            };
            staged.push((b_idx, n_idx, restored, node_meta));
        }
    }

    let mut kept_map = BTreeMap::new();
    let mut kept_domains = Vec::new();
    for d in meta.known_domains {
        if !active.contains(&d) {
            let entry = meta
                .nodes
                .get(&d)
                .map_or((0, None), |m| (m.revision, m.due));
            kept_map.insert(d.clone(), entry);
            kept_domains.push(d);
        }
    }

    *world
        .page_ledgers
        .get_mut()
        .unwrap_or_else(|e| e.into_inner()) = ledgers;
    world.now_ms = meta.now_ms;
    world.dropped_events = meta.dropped_events;
    world.commands = meta.commands;
    world.kept_domains = kept_map;
    world.persisted_tables = meta.tables;
    world.saved_packs = match plan {
        Some(active_plan) => {
            world.pack_plan = Some(active_plan.clone());
            meta.saved_packs.merge_with_plan(active_plan)
        }
        None => meta.saved_packs,
    };
    world.incoming.clear();
    for (b_idx, n_idx) in kept_nodes {
        let node = &mut world.batches[b_idx].nodes[n_idx];
        node.system.upstream_replaced();
    }
    for (b_idx, n_idx, restored, node_meta) in staged {
        let node = &mut world.batches[b_idx].nodes[n_idx];
        node.replace(restored);
        node.dirty = false;
        node.out.clear();
        node.revision = node_meta.revision;
        node.due = node_meta.due;
        node.publish(&mut world.views);
    }

    // 新启用的模块和停用过的模块可能持有早于本次存档的预约。
    // 不能把整个世界拉回旧时刻。休眠保持不变，逾期预约在下一毫秒处理一次。
    for node in world.batches.iter_mut().flat_map(|batch| &mut batch.nodes) {
        if node.due.is_some_and(|due| due <= world.now_ms) {
            node.due = world.now_ms.checked_add(1);
        }
    }
    Ok(LoadReport {
        kept_domains,
        dormant_packs,
    })
}
