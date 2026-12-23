//! 连厂房一起搭：在天然地面上搭汽机厂房，地下室挖出来，设备成形，已有的东西不动。
//! 不开世界：用服务端派工时的同一份结构查询与搭建清单。

#![cfg(feature = "factory")]

mod factory_bare;

use factory_bare::Site;
use mw_construct::BuildPlan;
use mw_play::default_items;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, AIR};

/// 平地：第 0 层以下是石头，以上是空气，四周大到装得下整座厂房。
fn ground() -> Site {
    let mut s = Site::open(101);
    let stone = s.reg.lookup("base:stone").unwrap();
    for cx in -6..=6 {
        for cz in -6..=6 {
            for cy in -2..=2 {
                let fill = if cy < 0 { stone } else { AIR };
                let pos = ChunkPos::new(cx, cy, cz);
                s.world.insert_chunk(pos, Chunk::filled(fill));
            }
        }
    }
    s.world.drain_events();
    s
}

/// `at` 处连厂房一起搭还差的清单：设备缺的格子，外加只占空地和天然地面的厂房。
fn plan(s: &Site, at: BlockPos) -> BuildPlan {
    let cells = s.state.structures.plan(at);
    let gaps = cells.iter().flatten().filter(|c| !c.ok);
    let device = BuildPlan::new(gaps.filter_map(|c| Some((c.pos, *c.expected.first()?))));
    let around = s.state.structures.hall_cells(at, &s.reg);
    let mut natural = Registry::new();
    mw_worldgen::Palette::register(&mut natural).unwrap();
    device.with_hall(
        around.unwrap_or_default(),
        |p| s.world.block(p),
        &s.reg,
        |name| natural.lookup(name).is_some(),
    )
}

fn has_hall(s: &Site, pos: BlockPos) -> bool {
    s.state.structures.has_hall(s.world.block(pos).unwrap())
}

#[test]
fn the_turbine_hall_goes_up_around_the_set_on_natural_ground() {
    let mut s = ground();
    let at = BlockPos::new(0, 0, 0);
    s.set(at, "base:grand_turbine_controller_t6");
    s.flush();
    assert!(has_hall(&s, at) && !has_hall(&s, BlockPos::new(-14, 0, 0)));

    // 前墙上先放一格玩家自己的方块，厂房要绕开它。
    let mine = at.offset([6, 3, -6]);
    s.set(mine, "base:glass");
    // 要立机座的一格里有水，直接填掉。
    let wet = at.offset([2, -6, 10]);
    s.set(wet, "base:water");
    s.flush();
    // 地下室中间一格，开工前是地面。
    let cellar = at.offset([7, -5, 10]);
    assert_ne!(s.world.block(cellar), Some(AIR));

    let cells = s.state.structures.plan(at).unwrap();
    let device = cells.iter().filter(|c| !c.ok).count();
    let all = plan(&s, at);
    let count = all.cells().len();
    assert!(count > device + 5_000, "{count} / {device}");
    for &(pos, block) in all.cells() {
        let placed = s.world.set_block(pos, block);
        assert!(placed.is_some(), "清单里的格子超出测试场地：{pos:?}");
    }
    s.flush();
    assert_eq!(s.state.structures.plan(at), None, "机组应已成形");
    assert_eq!(s.world.block(cellar), Some(AIR), "地下室挖空了");
    assert_eq!(s.world.block(mine), s.reg.lookup("base:glass"));
    assert_eq!(s.world.block(wet), s.reg.lookup("base:concrete"));

    // 设备已经成形时再要一份清单：没有缺的就什么也不排。
    assert_eq!(plan(&s, at).cells().len(), 0);
    // 拆掉一格屋顶再要，只补那一格。
    s.clear(at.offset([8, 12, 20]));
    s.flush();
    assert_eq!(plan(&s, at).cells().len(), 1);
}

/// 生存模式要从箱子里扣料，所以厂房用到的方块都得有对应物品。
#[test]
fn every_block_of_a_hall_can_be_carried() {
    let (items, _) = default_items().unwrap();
    for id in ["base:pool_core", "base:grand_turbine"] {
        for (_, block) in mw_mod_structure::hall_cells(id).unwrap() {
            let Some(name) = block else { continue };
            let item = mw_sandbox::mapping::item_for_block(&items, name);
            assert!(item.is_some(), "{name}");
        }
    }
}
