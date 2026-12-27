#![cfg(feature = "factory")]
//! 取回节点：贴着的箱子里有什么品种，就从管网里别的箱子补什么，补到 64 件为止。

mod node_fixture;
use mw_logistics::store::ItemStore as _;
use mw_logistics::Stack;
use mw_world::BlockRegistry;
use node_fixture::{build, z, Fx};

fn retriever() -> Fx {
    let mut fx = build();
    let id = fx.reg.lookup("base:transfer_retriever").unwrap();
    fx.world.set_block(z(1, 1), id);
    fx.settle();
    fx
}

fn stock(fx: &mut Fx, pos: mw_world::BlockPos, item: u32, count: u32) {
    let chest = fx.cont.chest_at(&fx.world, pos).unwrap();
    assert_eq!(chest.write().unwrap().give(Stack { item, count }), count);
}

#[test]
fn it_tops_up_the_kinds_the_chest_holds_and_leaves_others() {
    let mut fx = retriever();
    let (copper, iron) = (fx.id("copper_dust"), fx.id("iron_dust"));
    fx.give(copper, 1);
    stock(&mut fx, z(2, 0), copper, 40);
    stock(&mut fx, z(3, 0), copper, 100);
    stock(&mut fx, z(5, 1), iron, 10);
    fx.run(60.0);
    assert_eq!(fx.count(z(0, 1), copper), 64, "补到一组就停");
    let left: u32 = fx.at_dests(copper).iter().sum();
    assert_eq!(left, 141 - 64, "货没有丢");
    assert_eq!(fx.count(z(0, 1), iron), 0, "箱里没有的品种不取");
    assert_eq!(fx.ind.pipes().in_transit(), 0);
}

#[test]
fn an_empty_chest_fetches_nothing() {
    let mut fx = retriever();
    let copper = fx.id("copper_dust");
    stock(&mut fx, z(2, 0), copper, 20);
    fx.run(10.0);
    assert_eq!(fx.count(z(2, 0), copper), 20);
}
