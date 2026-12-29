//! 核对快照直编与 `persist.rs::encode_machine` 及 `PowerSave` 逐字节一致。

use super::*;
use crate::machine::{Batch, Machine};
use crate::persist::{encode_machine, MachinesSave};
use crate::persist_power::PowerSave;
use crate::plant::Plant;
use crate::recipe::{FluidIo, Mode, Recipe};
use crate::state::{ItemNames, MachineState, OrderState, SlotState};
use crate::turn::PowerClass;
use crate::Inventory;
use mw_power::{FlowAllocator, Grid, GridSpec, Port};
use mw_save::paged::PageLedger;
use mw_save::{decode_entries, SaveError, StateStore};
use std::collections::BTreeMap;

struct Table<'a>(&'a [String]);
impl ItemNames for Table<'_> {
    fn name(&self, id: u32) -> Option<String> {
        self.0.get(id as usize).cloned()
    }
    fn id(&self, name: &str) -> Option<u32> {
        self.0.iter().position(|k| k == name).map(|i| i as u32)
    }
}

#[derive(Default)]
struct MemStore {
    gen: bool,
    map: BTreeMap<String, Vec<u8>>,
}

impl StateStore for MemStore {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        Ok(self.map.get(domain).cloned())
    }
    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.map.insert(domain.to_string(), bytes.to_vec());
        Ok(())
    }
    fn immutable_generations(&self) -> bool {
        self.gen
    }
}

fn rich_state() -> MachineState {
    let recipe = Recipe {
        id: 42,
        min_tier: 2,
        inputs: vec![(0, 2), (99, 1)],
        outputs: vec![(1, 3)],
        fluids: FluidIo {
            inputs: vec![(5, 100)],
            outputs: vec![(6, 50)],
            source: true,
        },
        modes: vec![
            Mode {
                duration_ms: 1000,
                power: 20,
            },
            Mode {
                duration_ms: 500,
                power: 45,
            },
        ],
    };
    MachineState {
        input: vec![
            SlotState {
                item: 0,
                count: 8,
                reserved: 2,
                cap: 64,
            },
            SlotState {
                item: 99,
                count: 1,
                reserved: 0,
                cap: 16,
            },
        ],
        output: vec![SlotState {
            item: 1,
            count: 3,
            reserved: 1,
            cap: 32,
        }],
        order: Some(OrderState {
            recipe,
            remaining: 7,
            mode: 1,
        }),
        choice: Some(42),
        faces: 0x0155,
        batches: vec![Batch {
            seq: 9,
            recipe_id: 42,
            min_tier: 2,
            mode: Mode {
                duration_ms: 500,
                power: 45,
            },
            progress_ms: 250,
            inputs: vec![(0, 2), (99, 1)],
            outputs: vec![(1, 3)],
            fluid_in: vec![(5, 100)],
            fluid_out: vec![(6, 50)],
        }],
        next_seq: 10,
        energy_used: 12345,
        warm_ms: 333,
        warm_odd: true,
        valve_open: true,
        residue: Some(77),
        crowded: true,
        unsteady: true,
        tanks_in: vec![Some((5, 80)), None],
        tanks_out: vec![None, Some((6, 40))],
        reserved_out: vec![0, 50],
        turn: Turn {
            waited_ms: Some(900),
            class: PowerClass::Background,
        },
    }
}

#[test]
fn raw_encoding_matches_legacy_encoder_byte_for_byte() {
    let names = vec!["base:iron".to_string(), "base:plate".to_string()];
    let state = rich_state();
    let expected = encode_machine(&state, &Table(&names));
    let raw = RawMachine::from_state(state);
    let mut got = Vec::new();
    encode_raw(&mut got, &raw, &names);
    assert_eq!(got, expected);
}

#[test]
fn snapshot_paged_and_whole_match_legacy_persist() {
    let names: Arc<[String]> = Arc::from(["base:ore".to_string(), "base:ingot".to_string()]);
    let mut factory = Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(FlowAllocator),
    ));
    let mut m = Machine::new(
        1,
        1,
        Port {
            node: 0,
            tier: 1,
            width: 1,
            seq: 0,
        },
        Inventory::new(64),
        Inventory::new(64),
    );
    m.restore(rich_state());
    factory.plant.add_machine(m);
    factory.machines.park(BlockPos::new(-5, 2, 9), rich_state());
    factory.power.park(BlockPos::new(3, 4, -7), 888);

    let mut legacy = MemStore::default();
    let tbl = Table(&names);
    let ms = MachinesSave {
        factory: &mut factory,
        names: &tbl,
    };
    let legacy_m = mw_save::Persist::save_state(&ms);
    let ps = PowerSave {
        factory: &mut factory,
    };
    let legacy_p = mw_save::Persist::save_state(&ps);

    let snap_m = MachinesSnapshot::capture(&factory, Arc::clone(&names));
    let snap_p = PowerSnapshot::capture(&factory);
    let (mut lm, mut lp) = (PageLedger::default(), PageLedger::default());
    snap_m.write(&mut legacy, &mut lm).unwrap();
    snap_p.write(&mut legacy, &mut lp).unwrap();
    assert_eq!(legacy.map[MACHINES_DOMAIN], legacy_m);
    assert_eq!(legacy.map[POWER_DOMAIN], legacy_p);

    let mut paged = MemStore {
        gen: true,
        ..Default::default()
    };
    let snap_m = MachinesSnapshot::capture(&factory, Arc::clone(&names));
    let snap_p = PowerSnapshot::capture(&factory);
    snap_m.write(&mut paged, &mut lm).unwrap();
    snap_p.write(&mut paged, &mut lp).unwrap();
    let read_m = mw_save::paged_entries::read_entries(&mut paged, MACHINES_DOMAIN, &mut lm)
        .unwrap()
        .unwrap();
    let read_p = mw_save::paged_entries::read_entries(&mut paged, POWER_DOMAIN, &mut lp)
        .unwrap()
        .unwrap();
    assert_eq!(
        decode_entries(&read_m).unwrap(),
        decode_entries(&legacy_m).unwrap()
    );
    assert_eq!(
        decode_entries(&read_p).unwrap(),
        decode_entries(&legacy_p).unwrap()
    );
}
