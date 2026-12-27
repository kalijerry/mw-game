#![cfg(feature = "factory")]
//! 节点上装着的实物件：节点被拆时掉出来。

mod node_fixture;
use mw_world::AIR;
use node_fixture::{build, z};

#[test]
fn breaking_a_boosted_node_drops_its_kits() {
    let mut fx = build();
    fx.ind.pipes.set_node_kits(z(1, 1), 2).unwrap();
    fx.settle();
    let kit = fx.id("transfer_boost_kit");
    assert_eq!(fx.ind.installed_modules(z(1, 1)), ["transfer_boost_kit"; 2]);
    fx.world.set_block(z(1, 1), AIR);
    let events = fx.world.drain_events();
    fx.cond.on_events(&fx.world, &events);
    let drops = fx
        .ind
        .apply_with_pipes(&fx.world, &mut fx.cond, &mut fx.cont, &events);
    let got: Vec<(u32, u32)> = drops.into_iter().flat_map(|d| d.items).collect();
    assert_eq!(
        got.iter().filter(|g| g.0 == kit).map(|g| g.1).sum::<u32>(),
        2
    );
}
