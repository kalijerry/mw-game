//! 门模组层网络/事件联动、状态编解码容错、步长无关确定性与 64 位远坐标隔离测试。

use mw_gates::world_gate_network_later::GateSignal;
use mw_mod_gates::{
    address_text, parse_address, GateEvent, GatesModule, GatesSnapshot, LinkPhase, GATES_ID,
    MANIFEST,
};
use mw_runtime::{
    BlockPos, BuildError, Builder, Context, Coord, Module, ModuleSet, RawCmd, Stage, StateStore,
    StoreError, System, Wake, World, WorldConfig,
};
use std::collections::BTreeMap;

const FAR: Coord = 50_000_000_000;

#[derive(Clone, Default)]
struct SpyStore(BTreeMap<String, Vec<u8>>);
impl StateStore for SpyStore {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, StoreError> {
        Ok(self.0.get(domain).cloned())
    }
    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), StoreError> {
        self.0.insert(domain.into(), bytes.to_vec());
        Ok(())
    }
}

#[derive(Default)]
struct Tap(Vec<GateEvent>);
impl System for Tap {
    type Snapshot = Vec<GateEvent>;
    fn name(&self) -> &'static str {
        "base:gates_tap"
    }
    fn stage(&self) -> Stage {
        Stage::PostSim
    }
    fn first_wake(&self) -> Wake {
        Wake::At(1)
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        self.0.extend(ctx.events::<GateEvent>().map(|(_, e)| *e));
        ctx.changed();
        Wake::EveryTick
    }
    fn snapshot(&self) -> Self::Snapshot {
        self.0.clone()
    }
    fn save(&self) -> Vec<u8> {
        vec![]
    }
    fn restore(&self, _: u32, _: &[u8]) -> Result<Self, String> {
        Ok(Self::default())
    }
}
struct TapMod;
impl Module for TapMod {
    fn id(&self) -> &'static str {
        "base:gates_tap"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(Tap::default())
    }
}

struct Rig {
    world: World,
    op: u64,
}
impl Rig {
    fn new(seed: u64, tap: bool) -> Self {
        let mut set = ModuleSet::new();
        set.add(GatesModule);
        if tap {
            set.add(TapMod);
        }
        let cfg = WorldConfig {
            seed,
            ..Default::default()
        };
        Self {
            world: set.build(cfg).unwrap(),
            op: 0,
        }
    }
    fn submit_raw(&mut self, player: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        self.op += 1;
        let expected_revision = self.world.revision(GATES_ID).unwrap();
        let cmd = RawCmd {
            target: GATES_ID.into(),
            player,
            op: self.op,
            expected_revision,
            payload: payload.to_vec(),
        };
        self.world
            .submit(cmd)
            .map(|r| r.output)
            .map_err(|e| format!("{e:?}"))
    }
    fn submit(&mut self, player: u64, text: &str) -> Result<Vec<u8>, String> {
        self.submit_raw(player, text.as_bytes())
    }
    fn cmd(&mut self, text: &str) -> Vec<u8> {
        self.submit(1, text).expect(text)
    }
    fn cmds(&mut self, list: &[&str]) {
        for text in list {
            self.cmd(text);
        }
    }
    fn snap(&self) -> &GatesSnapshot {
        self.world.snapshot::<GatesSnapshot>().unwrap().1
    }
    fn events(&self) -> &[GateEvent] {
        self.world.snapshot::<Vec<GateEvent>>().unwrap().1
    }
}
fn save_all(w: &World) -> SpyStore {
    let mut store = SpyStore::default();
    w.save(&mut store).unwrap();
    store
}

#[test]
fn manifest_and_command_validation_wiring() {
    assert_eq!(MANIFEST.id, "gates");
    assert_eq!(MANIFEST.namespaces, &["gates"]);
    assert_eq!(MANIFEST.domains, &[GATES_ID]);
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());
    let mut rig = Rig::new(7, false);
    let long_label = format!("gate 0 {}", "x".repeat(81));
    let invalid: [&[u8]; 9] = [
        b"unknown_cmd",
        &[0xff, 0xfe],
        b"dial 0 1",
        b"accept 1 1",
        b"close",
        b"pass 1",
        b"trial 1 0",
        b"trial 7 10",
        long_label.as_bytes(),
    ];
    for payload in invalid {
        let before = rig.world.digest();
        assert!(rig.submit_raw(1, payload).is_err());
        assert_eq!(rig.world.digest(), before);
    }
    rig.cmds(&["gate 1 alpha", "supply 5000 10 20", "dial 0 1"]);
    let before = rig.world.digest();
    for bad in ["accept 2 0", "accept 0 9", "dial 0 1"] {
        assert!(rig.submit(1, bad).is_err());
    }
    assert_eq!(rig.world.digest(), before);
}

#[test]
fn network_redial_accept_switches_and_events() {
    let mut rig = Rig::new(19, true);
    let (raw_a, raw_b) = (rig.cmd("gate 1 alpha"), rig.cmd("gate 4 beta"));
    let text_a = std::str::from_utf8(&raw_a).unwrap();
    let text_b = std::str::from_utf8(&raw_b).unwrap();
    let addr_a = parse_address(text_a).unwrap();
    let addr_b = parse_address(text_b).unwrap();
    assert_ne!(addr_a, addr_b);
    assert_eq!(address_text(rig.snap().destinations[0].0), text_a);
    assert_eq!(address_text(rig.snap().destinations[1].0), text_b);
    assert_eq!(rig.snap().entries.len(), 2);

    rig.cmds(&["supply 20000 30 60", "dial 0 2"]);
    rig.world.advance(5_000).unwrap();
    assert_eq!(rig.snap().link, Some((addr_a, LinkPhase::Open)));
    rig.cmd("accept 0 1");
    assert!(rig.submit(100, "pass 4").is_err());
    rig.world.advance(1_000).unwrap();
    let e = rig.snap().ends;
    assert_eq!(e.sender_stock + e.in_transit + e.receiver_stock, 30);
    rig.cmd("accept 1 0");
    assert!(rig.submit(100, "pass 0").is_err());
    assert_eq!(rig.cmd("pass 1 100"), raw_a);
    assert_eq!(rig.snap().passages.get(&100), Some(&addr_a));
    rig.cmd("close");
    rig.world.advance(100).unwrap();
    assert_eq!(rig.snap().link, Some((addr_a, LinkPhase::Closed)));
    let c = rig.snap().ends;
    assert_eq!(c.in_transit, 0);
    assert_eq!(c.sender_stock + c.receiver_stock, 30);
    let ev = rig.events();
    assert!(ev.contains(&GateEvent::Settled(LinkPhase::Open)));
    assert!(ev.contains(&GateEvent::Signal(GateSignal::Open)));
    assert!(ev.contains(&GateEvent::Signal(GateSignal::Closed)));
    rig.cmd("dial 1 1");
    rig.world.advance(5_000).unwrap();
    assert_eq!(rig.snap().link, Some((addr_b, LinkPhase::Open)));
    assert_eq!(rig.cmd("pass 4 200"), raw_b);
    assert_eq!(rig.snap().passages.get(&200), Some(&addr_b));
}

#[test]
fn state_codec_roundtrip_and_rejects_bad_payloads() {
    let mut rig = Rig::new(23, false);
    rig.cmds(&["gate 1 east", "gate 2 west", "supply 20000 40 80"]);
    rig.cmd("dial 0 2");
    rig.world.advance(5_000).unwrap();
    rig.cmds(&["pass 2 11", "trial 1 60", "entrance"]);
    rig.world.advance(1_000).unwrap();

    let mut store = save_all(&rig.world);
    let dkey = GATES_ID.replace(':', "-");
    let key = store.0.keys().find(|k| k.contains(&dkey)).cloned().unwrap();
    let raw = store.0[&key].clone();
    let mut restored = Rig::new(23, false);
    restored.world.load(&mut store).unwrap();
    assert_eq!(restored.world.digest(), rig.world.digest());
    assert_eq!(restored.snap(), rig.snap());
    assert!(Rig::new(24, false).world.load(&mut store).is_err());

    let flip = |i: usize, m: u8| {
        let mut b = raw.clone();
        b[i] ^= m;
        b
    };
    let bads = [
        vec![],
        raw[..1].to_vec(),
        raw[..(raw.len() / 2)].to_vec(),
        raw[..(raw.len() - 1)].to_vec(),
        [raw.as_slice(), &[0xAA]].concat(),
        flip(0, 0xFF),
        flip(raw.len() - 1, 0x7F),
    ];
    for bad in bads {
        let mut bad_store = store.clone();
        bad_store.write_state(&key, &bad).unwrap();
        assert!(Rig::new(23, false).world.load(&mut bad_store).is_err());
    }
}

#[test]
fn step_size_independent_determinism() {
    let total = 10_000_u64;
    let build = || {
        let mut rig = Rig::new(31, false);
        rig.cmds(&["gate 1 relay", "supply 30000 50 100", "dial 0 2"]);
        rig.cmd("trial 1 25");
        rig.world
    };
    let (mut single, mut fixed, mut mixed) = (build(), build(), build());
    single.advance(total).unwrap();
    for _ in 0..(total / 500) {
        fixed.advance(500).unwrap();
    }
    let chunks = [250_u64, 750, 333, 667, 1_500, 17, 983, 5_500];
    let (mut elapsed, mut idx) = (0_u64, 0_usize);
    while elapsed < total {
        let step = chunks[idx % chunks.len()].min(total - elapsed);
        mixed.advance(step).unwrap();
        elapsed += step;
        idx += 1;
    }
    assert_eq!(fixed.digest(), single.digest());
    assert_eq!(mixed.digest(), single.digest());
    let base = save_all(&single).0;
    assert_eq!(save_all(&fixed).0, base);
    assert_eq!(save_all(&mixed).0, base);
}

#[test]
fn far_coord_64bit_isolation() {
    let (pos_a, pos_b) = (BlockPos::new(FAR, 128, -FAR), BlockPos::new(-FAR, -64, FAR));
    assert!(pos_a.x != pos_b.x && pos_a.z != pos_b.z);
    let (player_hi, player_lo) = ((FAR as u64) + 7, 7_u64);
    let mut rig = Rig::new(41, false);
    rig.cmds(&["gate 1 east", "gate 1 west", "supply 30000 20 40"]);
    rig.cmd("dial 0 1");
    rig.world.advance(5_000).unwrap();
    rig.cmd(&format!("pass 1 {player_hi}"));
    let addr_0 = rig.snap().destinations[0].0;
    rig.cmds(&["close", "dial 1 1"]);
    rig.world.advance(5_000).unwrap();
    rig.cmd(&format!("pass 1 {player_lo}"));
    let addr_1 = rig.snap().destinations[1].0;
    assert_eq!(rig.snap().passages.get(&player_hi), Some(&addr_0));
    assert_eq!(rig.snap().passages.get(&player_lo), Some(&addr_1));

    let seed_hi = 41_u64 | (1_u64 << 40);
    let mut world_hi = Rig::new(seed_hi, false);
    world_hi.cmd("gate 1 other_shard");
    assert_ne!(world_hi.snap().destinations[0].0, addr_0);

    let mut store = save_all(&rig.world);
    let mut copy = Rig::new(41, false);
    copy.world.load(&mut store).unwrap();
    assert_eq!(copy.world.digest(), rig.world.digest());
    assert_eq!(copy.snap().passages.get(&player_hi), Some(&addr_0));
    assert_eq!(copy.snap().passages.get(&player_lo), Some(&addr_1));
    assert!(Rig::new(seed_hi, false).world.load(&mut store).is_err());
}
