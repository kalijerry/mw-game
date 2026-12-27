#![cfg(feature = "factory")]
//! 就近节点和均衡节点：前者喂满最近的再给下一个，后者让各目的地的存量持平。

mod node_fixture;
use mw_logistics::store::ItemStore as _;
use mw_logistics::Stack;
use mw_mod_logistics::site::ChestAccess as _;
use mw_world::BlockRegistry;
use node_fixture::{build, z, Fx};

fn with_node(name: &str) -> Fx {
    let mut fx = build();
    let id = fx.reg.lookup(name).unwrap();
    fx.world.set_block(z(1, 1), id);
    fx.settle();
    fx
}

fn stock(fx: &mut Fx, pos: mw_world::BlockPos, item: u32, count: u32) {
    let chest = fx.cont.chest_at(&fx.world, pos).unwrap();
    assert_eq!(chest.write().unwrap().give(Stack { item, count }), count);
}

#[test]
fn the_near_node_serves_the_nearest_destination_first() {
    let mut fx = with_node("base:transfer_node_near");
    let dust = fx.id("copper_dust");
    fx.give(dust, 40);
    fx.run(30.0);
    assert_eq!(fx.at_dests(dust), [40, 0, 0]);
}

#[test]
fn the_near_node_overflows_to_the_next_destination_when_the_nearest_is_capped() {
    let mut fx = with_node("base:transfer_node_near");
    let dust = fx.id("copper_dust");
    // 最近的箱子塞到只剩 8 件的地方：27 格每格一组。
    let room = {
        let chest = fx.cont.chest_at(&fx.world, z(2, 0)).unwrap();
        let taken = chest.write().unwrap().give(Stack {
            item: dust,
            count: 1_000_000,
        });
        chest.write().unwrap().take(8, &|i| i == dust).unwrap();
        taken - 8
    };
    fx.give(dust, 40);
    fx.run(60.0);
    let [a, b, c] = fx.at_dests(dust);
    assert_eq!((a, b, c), (room + 8, 32, 0));
    assert_eq!(fx.count(z(0, 1), dust), 0);
}

#[test]
fn the_even_node_levels_the_destinations() {
    let mut fx = with_node("base:transfer_node_even");
    let dust = fx.id("copper_dust");
    stock(&mut fx, z(2, 0), dust, 20);
    fx.give(dust, 40);
    fx.run(60.0);
    assert_eq!(fx.at_dests(dust), [20, 20, 20]);
}

#[test]
fn a_saved_even_node_resumes_the_same_way() {
    let mut fx = with_node("base:transfer_node_even");
    let dust = fx.id("copper_dust");
    fx.give(dust, 24);
    fx.run(3.5);
    let mut store = mw_runtime::MemoryStore::default();
    fx.ind.save_transit(&mut store).unwrap();
    let mut other = with_node("base:transfer_node_even");
    other.ind.load_transit(&mut store).unwrap();
    assert_eq!(other.ind.pipes().save_nodes(), fx.ind.pipes().save_nodes());
}

fn set_rank(fx: &mut Fx, pos: mw_world::BlockPos, rank: i8) {
    let chest = fx.cont.chest_at(&fx.world, pos).unwrap();
    let mut held = chest.write().unwrap();
    let ranked = held.clone().with_rank(rank);
    held.replace(ranked);
}

#[test]
fn a_plain_node_fills_the_higher_rank_first_and_the_overflow_last() {
    let mut fx = with_node("base:transfer_node");
    let dust = fx.id("copper_dust");
    set_rank(&mut fx, z(2, 0), -1);
    set_rank(&mut fx, z(5, 1), 1);
    fx.give(dust, 40);
    fx.run(60.0);
    assert_eq!(fx.at_dests(dust), [0, 0, 40]);
}

#[test]
fn equal_ranks_still_take_turns() {
    let mut fx = with_node("base:transfer_node");
    let dust = fx.id("copper_dust");
    set_rank(&mut fx, z(2, 0), -1);
    fx.give(dust, 32);
    fx.run(60.0);
    assert_eq!(fx.at_dests(dust), [0, 16, 16]);
}

#[test]
fn a_hub_fills_the_higher_ranked_drawer_first() {
    let mut fx = build();
    let dust = fx.id("copper_dust");
    for (pos, name) in [
        (z(8, 1), "base:drawer_hub"),
        (z(8, 2), "base:drawer_1"),
        (z(8, 3), "base:drawer_1"),
    ] {
        let id = fx.reg.lookup(name).unwrap();
        fx.world.set_block(pos, id);
    }
    fx.settle();
    stock(&mut fx, z(8, 2), dust, 1);
    stock(&mut fx, z(8, 3), dust, 1);
    set_rank(&mut fx, z(8, 3), 1);
    let (_, hub) = fx.cont.chest_endpoint(&fx.world, z(8, 1)).unwrap();
    let sent = Stack {
        item: dust,
        count: 100,
    };
    assert_eq!(hub.write().unwrap().give(sent), 100);
    assert_eq!(fx.count(z(8, 3), dust), 101);
    assert_eq!(fx.count(z(8, 2), dust), 1);
}
