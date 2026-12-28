//! 主手工具对方块使用：判断与单机同一份（`mw_factory_host::tool_use`），拆除换成挖掘动作，
//! 于是触达、视线、区块权限、掉落、日志与重放都走挖掘那条路。

use mw_actions::base::BaseViews;
use mw_actions::Action;
use mw_factory_host::{is_wrench, tool_use, wrench_removes, ToolEffect, CABLE_CUTTER};
use mw_items::ItemRegistry;
use mw_session::PlayerId;
use mw_world::{BlockRegistry, Registry};

use super::block_table::BlockTable;

/// 基础参考表不含工业线方块，电缆原本按不可破坏处理。按本局方块表补上工具能拆的方块的
/// 破坏规格，拆除与挖掘共用这一份。
pub(super) fn add_specs(
    table: &mut BlockTable,
    block_names: &[String],
    registry: &Registry,
    items: &ItemRegistry,
) {
    // 电缆和管道在参考表里按不可破坏处理，工具要拆就得有破坏规格。
    let dismantles = |n: &&String| {
        let wrenched = registry.lookup(n).and_then(|id| registry.def(id));
        tool_use(CABLE_CUTTER, n).is_some()
            || wrenched.is_some_and(wrench_removes) && !table.breakable(n)
    };
    let missing: Vec<&String> = block_names.iter().filter(dismantles).collect();
    for name in missing {
        if let Some(spec) = registry.lookup(name).and_then(|id| {
            mw_mod_terrain::break_spec_from(registry, id, |block| {
                mw_sandbox::mapping::drop_for_block(items, block)
            })
        }) {
            table.override_block(name, spec, true);
        }
    }
}

/// 主手拿着对 `pos` 有效果的工具时返回替换后的动作；否则原样返回。扳手只在潜行时拆。
pub(super) fn resolve(
    views: &BaseViews<'_>,
    player: PlayerId,
    sneaking: bool,
    table: &BlockTable,
    action: Action,
) -> Action {
    let Action::UseBlock { pos, hand: 0, .. } = action else {
        return action;
    };
    let held = views.player.core(player.0).and_then(|p| p.active().held());
    let name = views
        .terrain
        .block(pos)
        .and_then(|b| views.terrain.break_spec(b));
    let effect = held.zip(name).and_then(|(held, spec)| {
        let key = &views.player.registry().get(held.item).key;
        // 库网扳手右键整个拆下（断面开关联机还没有）。
        if key == mw_vault_host::tools::WRENCH && mw_vault_host::tools::wrench_removes(&spec.name) {
            return Some(ToolEffect::Dismantle);
        }
        let wrenched = is_wrench(key)
            && sneaking
            && views
                .terrain
                .block(pos)
                .is_some_and(|b| table.full_def(b).is_some_and(wrench_removes));
        if wrenched {
            return Some(ToolEffect::Dismantle);
        }
        tool_use(key, &spec.name)
    });
    match effect {
        Some(ToolEffect::Dismantle) => Action::Break { pos, face: 0 },
        None => action,
    }
}
