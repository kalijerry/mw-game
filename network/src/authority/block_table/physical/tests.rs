//! 服务端规则表与各玩法包的方块登记逐项对比：实心、挡身体、可点选、可替换、液体、朝向族。
//! 客户端按同一套登记装配，这里有差就是两边各认各的。

use crate::authority::block_table::WalkBoxes;
use crate::authority::{
    create_world_with, new_world, pack_wire, AuthorityConfig, AuthorityGrants, NewWorldSpec,
};
use crate::save_read::load_consistent_save;
use mw_save::DirStore;
use mw_world::{BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, World, AIR};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn the_server_table_agrees_with_the_pack_registrations() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    create_world_with(&dir, &NewWorldSpec::new(7)).unwrap();
    let plan = new_world::pack_plan(None, mw_packs::Edition::Full).unwrap();
    let truth = new_world::block_registry(&plan).unwrap();
    // 和开服一样读存档：方块表只有名字，属性要服务端自己认回来。
    let publish = AuthorityConfig::new(&dir, AuthorityGrants::new()).publish;
    let mut save = load_consistent_save(&dir, &BTreeSet::new(), &publish).unwrap();
    pack_wire::prepare_blocks(&plan, &mut save.blocks).unwrap();
    let names = crate::save_read::block_names(&save.blocks);
    let mut saved = DirStore::open_readonly(&dir, &save.blocks).unwrap();
    let (items, _) = pack_wire::catalog(&plan, None, &[], &Default::default()).unwrap();
    let (_, table) =
        pack_wire::open(&plan, &mut saved, &items, (&names, &save.blocks), 7, 0).unwrap();

    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    let pos = BlockPos::new(1, 1, 1);
    let mut wrong: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for i in 0..names.len() as u32 {
        let id = BlockId(i);
        let name = names[i as usize].as_str();
        let Some(def) = truth.lookup(name).and_then(|t| truth.def(t)) else {
            continue;
        };
        let air = id == AIR;
        let solid = def.solid && !air;
        // 这份名单是故意让移动核对放行的薄件和开着的开合件。
        let let_through = mw_mod_blocks::passable(name);
        world.set_block(pos, id);
        // 整机的挡身体按整台外形算，单放一格比不出来。
        let hull = mw_world::hull_top_mm(&world, &truth, pos).is_some()
            || mw_world::hull::hull_boxes(&world, &truth, pos).is_some();
        let empty = matches!(table.walk_boxes(&world, pos), WalkBoxes::Empty);
        let sunk = truth.submerged_in(truth.lookup(name).unwrap()).is_some();
        let pointed = !air && (def.solid || (def.visible && (!def.liquid || sunk)));
        let replaceable = !air
            && !def.liquid
            && def.break_ms == 0
            && (!def.solid || name.starts_with("base:loose_"));
        for (what, same) in [
            ("实心", table.is_solid(id) == solid),
            ("挡身体", hull || empty == (!solid || let_through)),
            ("可点选", table.is_selectable(id) == pointed),
            ("可替换", table.is_replaceable(id) == replaceable),
            ("液体", table.is_liquid(id) == def.liquid),
        ] {
            if !same {
                wrong.entry(what).or_default().push(name);
            }
        }
        let truth_id = truth.lookup(name).unwrap();
        if let Some(state) = truth.state(truth_id) {
            let turns = |look| mw_world::placed_variant(Some(state), truth_id, 2, look);
            let looks = (0..=u8::MAX).filter(|&l| l != mw_world::LOOK_NONE);
            let want: BTreeSet<_> = looks
                .clone()
                .filter_map(turns)
                .filter_map(|t| truth.def(t).map(|d| d.name.as_str()))
                .collect();
            let got: BTreeSet<_> = looks
                .filter_map(|l| table.placed(id, 2, l))
                .filter_map(|b| table.name(b))
                .collect();
            if want != got {
                wrong.entry("朝向族").or_default().push(name);
            }
        }
    }
    let report: Vec<String> = wrong
        .iter()
        .map(|(what, list)| format!("{what}（{} 个）：{}", list.len(), list.join(" ")))
        .collect();
    assert!(
        report.is_empty(),
        "服务端和登记不一致：\n{}",
        report.join("\n")
    );
}

/// 服务端参考表和完整登记各装配了一部分方块；同一个名字的朝向状态数要一样，
/// 否则总有一边认不出朝向。
#[test]
fn facings_in_the_reference_table_survive_in_the_full_one() {
    let base = crate::authority::block_table::reference().unwrap();
    let full = crate::authority::block_table::packs().unwrap();
    let family = |table: &mw_world::Registry, id| {
        table
            .state(id)
            .map(|s: mw_world::state::StateInfo| s.kind.variants())
    };
    let wrong: Vec<&str> = (0..base.len() as u32)
        .filter_map(|i| {
            let def = base.def(BlockId(i))?;
            let other = full.lookup(&def.name)?;
            let same = family(base, BlockId(i)) == family(full, other);
            (!same).then_some(def.name.as_str())
        })
        .collect();
    assert!(wrong.is_empty(), "朝向状态数不一致：{wrong:?}");
}
