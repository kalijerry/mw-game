//! 原子拒收异种残液、满库时副产物与容器留在机器内且跨存档不丢失。

use super::rig::{setup, LINE, M1, M2, PORT, RACK, TERM};
use mw_save::{SaveError, StateStore};
use mw_vault::media::Medium;
use mw_vault::vault::Stock;
use mw_vault_host::{written_card_with, PatternDraft, VaultNet};
use mw_world::{BlockRegistry, Chunk, ChunkPos, World, AIR};
use std::collections::BTreeMap;

#[derive(Default)]
struct Mem(BTreeMap<String, Vec<u8>>);

impl StateStore for Mem {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        Ok(self.0.get(domain).cloned())
    }
    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.0.insert(domain.to_owned(), bytes.to_vec());
        Ok(())
    }
}

#[test]
fn atomic_feed_refuses_foreign_fluid_and_reclaim_survives_full_vault_save() {
    let mut rig = setup();
    let iron = rig.items.id("iron_ingot").unwrap().0;
    let out_item = rig.items.id("iron_plate").unwrap().0;
    let bucket = rig.items.id("bucket").unwrap().0;
    let water = rig.state.industry.shop.fluid_id("water").unwrap();
    let oxygen = rig.state.industry.shop.fluid_id("oxygen").unwrap();

    // 在两台机器输入罐放异种流体：订单不能把物品或水放进机器。
    for pos in [M1, M2] {
        rig.state
            .industry
            .with_machine(pos, |m| {
                m.tanks_in[0].write().unwrap().fill(oxygen, 100).unwrap();
            })
            .unwrap();
    }
    let draft = PatternDraft {
        processing: true,
        inputs: std::array::from_fn(|i| (i == 0).then_some((iron, 2))),
        outputs: std::array::from_fn(|i| (i == 0).then_some((out_item, 1))),
        fluid_inputs: vec![("water".into(), 500)],
        ..PatternDraft::default()
    };
    let fluid_lookup = |k: &str| rig.state.industry.shop.fluid_id(k);
    let stack = written_card_with(&rig.items, &rig.recipes, &draft, &fluid_lookup).unwrap();
    assert!(rig
        .net
        .card_insert(PORT, 0, stack, &rig.items, &rig.world, &rig.reg));
    rig.net.stock(TERM).unwrap().insert(Medium::Item, iron, 2);
    rig.net
        .stock(TERM)
        .unwrap()
        .insert(Medium::Fluid, water, 500);
    assert!(rig
        .net
        .start_order(TERM, out_item, 1, &rig.items, Some(&rig.state)));
    for _ in 0..4 {
        rig.net
            .tick_orders(Some(&mut rig.state), &rig.world, &rig.items, 100);
    }
    for pos in [M1, M2] {
        let held = rig
            .state
            .industry
            .read_machine(pos, |m| m.input.items())
            .unwrap();
        assert!(held.is_empty(), "异种残液拦住整批送料时不应塞进任何物品");
    }

    // 清掉 M1 残液并拔掉物品盘，验证副产物容器先留在机器里，存档重开补盘后自动回库。
    rig.state
        .industry
        .with_machine(M1, |m| {
            m.tanks_in[0].write().unwrap().drain(u32::MAX);
        })
        .unwrap();
    for _ in 0..3 {
        rig.net
            .tick_orders(Some(&mut rig.state), &rig.world, &rig.items, 100);
    }
    let f_out = rig.state.industry.items().id("iron_plate").unwrap().0;
    let f_bucket = rig.state.industry.items().id("bucket").unwrap().0;
    let saved_disk = rig.net.racks().eject(RACK, 0).unwrap();
    rig.state
        .industry
        .with_machine(M1, |m| {
            m.output.insert(f_out, 1);
            m.output.insert(f_bucket, 1);
        })
        .unwrap();
    rig.net
        .tick_orders(Some(&mut rig.state), &rig.world, &rig.items, 100);
    assert_eq!(
        rig.state
            .industry
            .read_machine(M1, |m| m.output.count(f_bucket))
            .unwrap(),
        1,
        "无盘可放时容器必须留在机器里，不能丢失"
    );

    let mut store = Mem::default();
    assert!(rig.net.save_state(&mut store, &rig.items).is_empty());
    let mut loaded = VaultNet::new(&rig.reg);
    let events = {
        let mut w = World::new();
        w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        w.drain_events();
        for (pos, name) in [
            (RACK, "base:vault_rack"),
            (LINE, "base:vault_line_light"),
            (TERM, "base:vault_term"),
            (PORT, "base:vault_port_feed"),
            (M1, "base:coke_oven"),
            (M2, "base:coke_oven"),
        ] {
            w.set_block(pos, rig.reg.lookup(name).unwrap());
        }
        w.drain_events()
    };
    loaded.apply(&rig.world, &events, &events);
    assert!(loaded.load_state(&mut store, &rig.items).is_empty());
    loaded.racks().insert(RACK, 0, saved_disk).unwrap();
    loaded.tick_orders(Some(&mut rig.state), &rig.world, &rig.items, 100);
    let stock = loaded.stock(TERM).unwrap();
    assert_eq!(stock.total(Medium::Item, bucket), 1);
    assert_eq!(stock.total(Medium::Item, out_item), 1);
    assert_eq!(
        rig.state
            .industry
            .read_machine(M1, |m| m.output.count(f_bucket))
            .unwrap(),
        0
    );
}
