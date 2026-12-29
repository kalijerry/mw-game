//! 单供料口接多台机器并行分单、唤醒等待任务与回收未写明副产物/容器。

use std::collections::BTreeMap;

use mw_vault::card::{Amount, Card, CardBook, CardKind, MachineId};
use mw_vault::codec::{decode_card, encode_card, Names};
use mw_vault::dispatch::{Dispatch, Endpoints};
use mw_vault::engine::{Engine, Stall};
use mw_vault::job::State;
use mw_vault::media::{Limits, Medium, Store};
use mw_vault::plan::{FirstMaker, Request};
use mw_vault::processor::Processor;
use mw_vault::vault::Stock;
use mw_vault::vault::Vault;

const PORT: MachineId = 1;
const M1: MachineId = (1 << 29) | 1;
const M2: MachineId = (2 << 29) | 1;
const FLUID_WATER: u32 = 1;
const FLUID_STEAM: u32 = 2;
const ITEM_OUT: u32 = 100;
const ITEM_BYPRODUCT: u32 = 101;
const ITEM_CONTAINER: u32 = 102;

struct Plain;
impl Names for Plain {
    fn name(&self, _: Medium, key: u32) -> Option<String> {
        Some(key.to_string())
    }
    fn key(&self, _: Medium, name: &str) -> Option<u32> {
        name.parse().ok()
    }
}

#[derive(Default)]
struct DualBench {
    fed: BTreeMap<MachineId, Vec<Amount>>,
    out_items: BTreeMap<MachineId, BTreeMap<u32, u64>>,
    out_fluids: BTreeMap<MachineId, BTreeMap<u32, u64>>,
}

impl DualBench {
    fn finish(&mut self, m: MachineId) {
        if self.fed.remove(&m).is_some() {
            *self
                .out_items
                .entry(m)
                .or_default()
                .entry(ITEM_OUT)
                .or_default() += 1;
            *self
                .out_items
                .entry(m)
                .or_default()
                .entry(ITEM_BYPRODUCT)
                .or_default() += 1;
            *self
                .out_items
                .entry(m)
                .or_default()
                .entry(ITEM_CONTAINER)
                .or_default() += 1;
            *self
                .out_fluids
                .entry(m)
                .or_default()
                .entry(FLUID_STEAM)
                .or_default() += 250;
        }
    }
}

impl Endpoints for DualBench {
    fn exists(&self, m: MachineId) -> bool {
        m == M1 || m == M2
    }

    fn feed(&mut self, m: MachineId, inputs: &[Amount]) -> Result<(), Stall> {
        if self.fed.contains_key(&m) {
            return Err(Stall::Busy);
        }
        self.fed.insert(m, inputs.to_vec());
        Ok(())
    }

    fn collect(&mut self, m: MachineId, want: Amount) -> u64 {
        let map = match want.medium {
            Medium::Item => self.out_items.get_mut(&m),
            Medium::Fluid => self.out_fluids.get_mut(&m),
        };
        let Some(entry) = map.and_then(|s| s.get_mut(&want.key)) else {
            return 0;
        };
        let take = (*entry).min(want.qty);
        *entry -= take;
        if *entry == 0 {
            if let Some(s) = match want.medium {
                Medium::Item => self.out_items.get_mut(&m),
                Medium::Fluid => self.out_fluids.get_mut(&m),
            } {
                s.remove(&want.key);
            }
        }
        take
    }

    fn stalled(&self, _: MachineId) -> Option<Stall> {
        None
    }

    fn reclaim(
        &mut self,
        m: MachineId,
        keep: &BTreeMap<(Medium, u32), u64>,
        vault: &mut dyn Stock,
    ) -> bool {
        let mut leftover = false;
        let items: Vec<(u32, u64)> = self
            .out_items
            .get(&m)
            .map(|s| s.iter().map(|(&k, &v)| (k, v)).collect())
            .unwrap_or_default();
        for (k, held) in items {
            let spare = held.saturating_sub(keep.get(&(Medium::Item, k)).copied().unwrap_or(0));
            if spare == 0 {
                continue;
            }
            let rest = vault.insert(Medium::Item, k, spare).rest;
            let moved = spare - rest;
            if moved > 0 {
                if let Some(s) = self.out_items.get_mut(&m) {
                    let left = s.get(&k).copied().unwrap_or(0) - moved;
                    if left == 0 {
                        s.remove(&k);
                    } else {
                        s.insert(k, left);
                    }
                }
            }
            leftover |= rest > 0;
        }
        let fluids: Vec<(u32, u64)> = self
            .out_fluids
            .get(&m)
            .map(|s| s.iter().map(|(&k, &v)| (k, v)).collect())
            .unwrap_or_default();
        for (k, held) in fluids {
            let spare = held.saturating_sub(keep.get(&(Medium::Fluid, k)).copied().unwrap_or(0));
            if spare == 0 {
                continue;
            }
            let rest = vault.insert(Medium::Fluid, k, spare).rest;
            let moved = spare - rest;
            if moved > 0 {
                if let Some(s) = self.out_fluids.get_mut(&m) {
                    let left = s.get(&k).copied().unwrap_or(0) - moved;
                    if left == 0 {
                        s.remove(&k);
                    } else {
                        s.insert(k, left);
                    }
                }
            }
            leftover |= rest > 0;
        }
        leftover
    }
}

fn ten_item_fluid_card() -> Card {
    let mut inputs: Vec<Amount> = (1..=10).map(|k| Amount::item(k, 1)).collect();
    inputs.push(Amount::fluid(FLUID_WATER, 500));
    Card {
        id: 1,
        kind: CardKind::Process,
        priority: 0,
        inputs,
        outputs: vec![Amount::item(ITEM_OUT, 1)],
        duration_ms: 10,
        machine: Some(PORT),
        maybe: Vec::new(),
    }
}

#[test]
fn one_port_with_two_machines_runs_parallel_survives_save_and_reclaims_extras() {
    let card = ten_item_fluid_card();
    let decoded = decode_card(&encode_card(&card, &Plain).unwrap(), &Plain).unwrap();
    assert_eq!(decoded.inputs.len(), 11);

    let mut book = CardBook::new();
    assert!(book.add(decoded));
    let mut engine = Engine::new(book);
    engine.wait_for_machines();
    engine.set_machine_pools(BTreeMap::from([(PORT, vec![M1, M2])]));

    let mut vault = Vault::new();
    vault.add_disk(
        1,
        Store::new(
            Medium::Item,
            Limits {
                kinds: 32,
                total: 10_000,
            },
        ),
    );
    vault.add_disk(
        2,
        Store::new(
            Medium::Fluid,
            Limits {
                kinds: 8,
                total: 10_000,
            },
        ),
    );
    for k in 1..=10 {
        vault.insert(Medium::Item, k, 4);
    }
    vault.insert(Medium::Fluid, FLUID_WATER, 2_000);

    let cpu = Processor {
        parallel: 4,
        item_buffer: u64::MAX,
        fluid_buffer: u64::MAX,
    };
    let req = [Request {
        medium: Medium::Item,
        key: ITEM_OUT,
        qty: 4,
    }];
    let job = engine
        .submit(1, &mut vault, &req, &FirstMaker, cpu)
        .unwrap();
    let mut dispatch = Dispatch::default();
    let mut bench = DualBench::default();

    dispatch.tick(&mut engine, &mut bench, &mut vault);
    assert_eq!(bench.fed.len(), 2, "两台机器应同时收到整批料");
    assert!(bench.fed.contains_key(&M1) && bench.fed.contains_key(&M2));
    assert_eq!(bench.fed[&M1].len(), 11);
    assert_eq!(bench.fed[&M2].len(), 11);

    // 读档后保持两台机器占用，不会重复送料。
    let saved = engine.save(&Plain).unwrap();
    let mut engine = Engine::load(engine.book.clone(), &saved, &Plain).unwrap();
    engine.wait_for_machines();
    engine.set_machine_pools(BTreeMap::from([(PORT, vec![M1, M2])]));
    let mut dispatch = Dispatch::load(&dispatch.save()).unwrap();
    dispatch.tick(&mut engine, &mut bench, &mut vault);
    assert_eq!(bench.fed.len(), 2);

    // 第一轮完工 -> 自动回收副产物与容器，并立刻补发第 3、4 批。
    bench.finish(M1);
    bench.finish(M2);
    engine.advance(100, &mut vault);
    dispatch.tick(&mut engine, &mut bench, &mut vault);
    dispatch.tick(&mut engine, &mut bench, &mut vault);
    assert_eq!(bench.fed.len(), 2);
    assert_eq!(vault.total(Medium::Item, ITEM_BYPRODUCT), 2);
    assert_eq!(vault.total(Medium::Item, ITEM_CONTAINER), 2);
    assert_eq!(vault.total(Medium::Fluid, FLUID_STEAM), 500);

    bench.finish(M1);
    bench.finish(M2);
    engine.advance(200, &mut vault);
    dispatch.tick(&mut engine, &mut bench, &mut vault);
    assert_eq!(engine.job(job).unwrap().state, State::Done);
    assert_eq!(vault.total(Medium::Item, ITEM_OUT), 4);
    assert_eq!(vault.total(Medium::Item, ITEM_BYPRODUCT), 4);
    assert_eq!(vault.total(Medium::Item, ITEM_CONTAINER), 4);
    assert_eq!(vault.total(Medium::Fluid, FLUID_STEAM), 1_000);
    assert_eq!(vault.total(Medium::Fluid, FLUID_WATER), 0);
    for k in 1..=10 {
        assert_eq!(vault.total(Medium::Item, k), 0);
    }
    assert!(bench.out_items.values().all(BTreeMap::is_empty));
    assert!(bench.out_fluids.values().all(BTreeMap::is_empty));
}
