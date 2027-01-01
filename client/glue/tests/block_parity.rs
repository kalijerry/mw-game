//! 客户端和服务端的方块登记逐项对比：两边各装配各的，有一处不一样就会出现走不过去、
//! 放下后区块装不上、机器认不出朝向这类问题。
//!
//! 外形和连接组来自资源包，服务端不读，另由 `mw-play` 的 `walk_shapes` 核对。

use mw_world::{BlockDef, BlockId, BlockRegistry, Registry};
use std::collections::BTreeMap;

fn names(table: &Registry) -> BTreeMap<String, BlockId> {
    (0..table.len() as u32)
        .filter_map(|i| Some((table.def(BlockId(i))?.name.clone(), BlockId(i))))
        .collect()
}

/// 朝向、开合这类状态族：变体个数和打头的方块。
fn family(table: &Registry, id: BlockId) -> Option<(u8, String)> {
    let state = table.state(id)?;
    let first = table.def(state.first)?.name.clone();
    Some((state.kind.variants(), first))
}

fn differences(a: &BlockDef, b: &BlockDef) -> Vec<&'static str> {
    [
        ("实心", a.solid == b.solid),
        ("遮挡", a.opaque == b.opaque),
        ("可见", a.visible == b.visible),
        ("液体", a.liquid == b.liquid),
        ("挖掘耗时", a.break_ms == b.break_ms),
        ("可使用", a.usable == b.usable),
        ("发光", a.emission == b.emission),
        ("重力", a.falling == b.falling),
        ("需支撑", a.needs_support == b.needs_support),
    ]
    .into_iter()
    .filter_map(|(what, same)| (!same).then_some(what))
    .collect()
}

#[test]
fn the_client_and_the_server_register_the_same_blocks() {
    let client = mw_play::default_blocks().unwrap();
    let server = mw_network::authority::block_definitions().unwrap();
    let (ours, theirs) = (names(&client), names(server));
    let mut wrong: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for name in theirs.keys().filter(|n| !ours.contains_key(*n)) {
        wrong.entry("客户端没有").or_default().push(name);
    }
    for (name, &id) in &ours {
        let Some(&other) = theirs.get(name) else {
            wrong.entry("服务端没有").or_default().push(name);
            continue;
        };
        let (Some(a), Some(b)) = (client.def(id), server.def(other)) else {
            continue;
        };
        for what in differences(a, b) {
            wrong.entry(what).or_default().push(name);
        }
        if family(&client, id) != family(server, other) {
            wrong.entry("朝向状态数").or_default().push(name);
        }
    }
    let report: Vec<String> = wrong
        .iter()
        .map(|(what, list)| format!("{what}（{} 个）：{}", list.len(), list.join(" ")))
        .collect();
    assert!(report.is_empty(), "两边登记不一致：\n{}", report.join("\n"));
}

#[test]
fn cave_biome_blocks_are_registered_and_resolved_on_both_sides() {
    use mw_worldgen::cave_ecology_blocks::{lookup_cave_ecology_blocks, CAVE_ECOLOGY_BLOCK_SPECS};

    let client = mw_play::default_blocks().unwrap();
    let server = mw_network::authority::block_definitions().unwrap();

    for (side, reg) in [("client", &client), ("server", server)] {
        let eco = lookup_cave_ecology_blocks(reg);
        assert!(eco.pack_ice.is_some(), "{side}: 缺少 base:pack_ice");
        for spec in &CAVE_ECOLOGY_BLOCK_SPECS {
            let id = reg
                .lookup(spec.id)
                .unwrap_or_else(|| panic!("{side}: 缺少 {}", spec.id));
            let def = reg.def(id).expect("valid block id");
            let want_translucent = matches!(spec.short_name, "icicle" | "brittle_ice");
            assert_eq!(def.solid, spec.solid, "{side}: {} solid", spec.id);
            assert_eq!(def.opaque, spec.opaque, "{side}: {} opaque", spec.id);
            assert_eq!(
                def.translucent, want_translucent,
                "{side}: {} translucent",
                spec.id
            );
            assert_eq!(def.break_ms, spec.break_ms, "{side}: {} break_ms", spec.id);
            assert_eq!(def.emission, spec.emission, "{side}: {} emission", spec.id);
            assert_eq!(
                def.emission_color, spec.emission_color,
                "{side}: {} emission_color",
                spec.id
            );
            let h = def.harvest.expect("cave biome block harvest requirement");
            assert_eq!(h.kind, spec.tool, "{side}: {} tool", spec.id);
            assert_eq!(h.min_tier, spec.min_tier, "{side}: {} min_tier", spec.id);
        }
    }
}
