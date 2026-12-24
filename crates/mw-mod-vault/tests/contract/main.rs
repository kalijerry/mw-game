//! 库网与盘架接线模块（mw-mod-vault）契约测试。

use mw_mod_vault::{Medium, VaultChanged, VaultModule, VaultSnapshot, VaultSystem, VAULT_ID};
use mw_runtime::{
    BuildError, Builder, Context, Module, ModuleSet, RawCmd, Stage, System, Wake, World,
    WorldConfig,
};
use std::sync::{Arc, Mutex};
mod drive_ops;

fn cfg(threads: usize) -> WorldConfig {
    WorldConfig {
        seed: 37,
        tick_ms: 50,
        threads,
    }
}

fn cmd(op: u64, expected_revision: u64, text: &str) -> RawCmd {
    RawCmd {
        target: VAULT_ID.into(),
        player: match text.split_ascii_whitespace().next() {
            Some("acl_set" | "insert" | "extract" | "query") => text
                .split_ascii_whitespace()
                .nth(1)
                .unwrap()
                .parse()
                .unwrap(),
            _ => 1,
        },
        op,
        expected_revision,
        payload: text.as_bytes().to_vec(),
    }
}

#[derive(Clone, Default)]
struct VaultObs(Arc<Mutex<Vec<VaultChanged>>>);

impl System for VaultObs {
    type Snapshot = usize;
    fn name(&self) -> &'static str {
        "base:vault_obs"
    }
    fn stage(&self) -> Stage {
        Stage::Snapshot
    }
    fn first_wake(&self) -> Wake {
        Wake::EveryTick
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let mut g = self.0.lock().unwrap();
        let mut any = false;
        for (_, ev) in ctx.events::<VaultChanged>() {
            g.push(*ev);
            any = true;
        }
        drop(g);
        if any {
            ctx.changed();
        }
        Wake::EveryTick
    }
    fn snapshot(&self) -> usize {
        self.0.lock().unwrap().len()
    }
    fn save(&self) -> Vec<u8> {
        vec![]
    }
    fn restore(&self, _: u32, _: &[u8]) -> Result<Self, String> {
        Ok(Self::default())
    }
}

struct ObsMod(VaultObs);

impl Module for ObsMod {
    fn id(&self) -> &'static str {
        "base:vault_obs"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(self.0.clone())
    }
}

fn snap(w: &World) -> &VaultSnapshot {
    w.snapshot::<VaultSnapshot>().unwrap().1
}

fn run_seq(w: &mut World, seq: &[&str]) -> u64 {
    let mut rev = w.snapshot::<VaultSnapshot>().unwrap().0;
    for (idx, row) in seq.iter().enumerate() {
        rev = w.submit(cmd((idx + 1) as u64, rev, row)).unwrap().revision;
    }
    rev
}

#[test]
fn topology_acl_priority_reconnect_and_events() {
    let obs = VaultObs::default();
    let mut set = ModuleSet::new();
    set.add(VaultModule).add(ObsMod(obs.clone()));
    let mut w = set.build(cfg(1)).unwrap();

    let setup = [
        "place 0 0 0 vault_hub_core",
        "place 1 0 0 vault_line_trunk",
        "place 1 1 0 vault_term",
        "place 2 0 0 vault_rack",
        "place 1 0 1 vault_rack",
        "disk_add 2 0 0 item 1 -2",
        "disk_add 1 0 1 item 1 5",
        "disk_add 2 0 0 fluid 1 0",
    ];
    let mut rev = run_seq(&mut w, &setup);

    // 玩家 2 未授权前不可查询或存取，也不可移除最后一位管理者。
    assert!(w
        .submit(cmd(20, rev, "insert 2 1 1 0 item 10 100"))
        .is_err());
    assert!(w.submit(cmd(21, rev, "query 2 1 1 0 item 10")).is_err());
    assert!(w.submit(cmd(22, rev, "acl_set 1 1 7")).is_err());

    rev = w.submit(cmd(23, rev, "acl_set 1 2 7")).unwrap().revision;
    assert!(w.submit(cmd(24, rev, "acl_set 2 1 0")).is_err());

    let in_item = w
        .submit(cmd(25, rev, "insert 2 1 1 0 item 10 100"))
        .unwrap();
    assert_eq!(u64::from_le_bytes(in_item.output.try_into().unwrap()), 100);
    let in_fluid = w
        .submit(cmd(26, in_item.revision, "insert 2 1 1 0 fluid 20 5000"))
        .unwrap();
    assert_eq!(
        u64::from_le_bytes(in_fluid.output.try_into().unwrap()),
        5000
    );
    let out_item = w
        .submit(cmd(27, in_fluid.revision, "extract 2 1 1 0 item 10 30"))
        .unwrap();
    assert_eq!(u64::from_le_bytes(out_item.output.try_into().unwrap()), 30);

    w.step().unwrap();
    assert_eq!(w.dropped_events(), 0);
    let after = snap(&w);
    assert_eq!(after.online_devices, 3);
    assert_eq!(after.total_inserted, 5100);
    assert_eq!(after.total_extracted, 30);
    let rack_b = after.racks.iter().find(|r| r.pos == [1, 0, 1]).unwrap();
    assert_eq!(rack_b.used_items, 70);

    assert_eq!(
        *obs.0.lock().unwrap(),
        vec![
            VaultChanged {
                terminal: [1, 1, 0],
                medium: Medium::Item,
                key: 10,
                delta: 100,
            },
            VaultChanged {
                terminal: [1, 1, 0],
                medium: Medium::Fluid,
                key: 20,
                delta: 5000,
            },
            VaultChanged {
                terminal: [1, 1, 0],
                medium: Medium::Item,
                key: 10,
                delta: -30,
            },
        ]
    );

    // 拆掉干线线缆：终端离线无法读写，但重接后存货完全守恒。
    let rev = w.snapshot::<VaultSnapshot>().unwrap().0;
    let rm = w.submit(cmd(28, rev, "remove 1 0 0")).unwrap();
    assert_eq!(u32::from_le_bytes(rm.output.try_into().unwrap()), 0);
    w.step().unwrap();
    assert_eq!(snap(&w).online_devices, 0);
    let rev = w.snapshot::<VaultSnapshot>().unwrap().0;
    assert!(w.submit(cmd(29, rev, "query 2 1 1 0 item 10")).is_err());

    let rev = w
        .submit(cmd(30, rev, "place 1 0 0 vault_line_trunk"))
        .unwrap()
        .revision;
    let q_item = w.submit(cmd(31, rev, "query 2 1 1 0 item 10")).unwrap();
    assert_eq!(u64::from_le_bytes(q_item.output.try_into().unwrap()), 70);
    let q_fluid = w
        .submit(cmd(32, q_item.revision, "query 2 1 1 0 fluid 20"))
        .unwrap();
    assert_eq!(u64::from_le_bytes(q_fluid.output.try_into().unwrap()), 5000);

    // 拆除盘架退回全部存储盘，随后系统进入空闲。
    let rm_rack = w.submit(cmd(33, q_fluid.revision, "remove 1 0 1")).unwrap();
    assert_eq!(u32::from_le_bytes(rm_rack.output.try_into().unwrap()), 1);
    w.step().unwrap();
    assert_eq!(snap(&w).rack_count, 1);

    let mut plain = ModuleSet::new();
    plain.add(VaultModule);
    let mut idle_w = plain.build(cfg(1)).unwrap();
    assert_eq!(idle_w.step().unwrap().systems_run, 0);
    let _ = idle_w
        .submit(cmd(1, 0, "place 0 0 0 vault_hub_core"))
        .unwrap();
    assert_eq!(idle_w.step().unwrap().systems_run, 1);
    assert_eq!(idle_w.step().unwrap().systems_run, 0);
}
