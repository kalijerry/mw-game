//! 运行时命令日志/重放一致性、幂等去重、乱序/过期拒收、保存续跑等价与远坐标 `Coord` 接线测试。

use mw_runtime::{
    hash_bits, put3, take3, BuildError, Builder, CommandError, Context, Coord, GroupCmd,
    MemoryStore, Module, ModuleSet, Part, RawCmd, System, Wake, World, WorldConfig,
};
use std::collections::BTreeMap;

const SYS_A: &str = "base:ledger_a";
const SYS_B: &str = "base:ledger_b";
const EDGE: Coord = 100_000_000_000;
const HI_BIT: Coord = 1_i64 << 32;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct LedgerState {
    acc: u64,
    sites: BTreeMap<[Coord; 3], i64>,
}

impl LedgerState {
    fn encode(&self) -> Vec<u8> {
        let (acc, len) = (
            self.acc.to_le_bytes(),
            (self.sites.len() as u64).to_le_bytes(),
        );
        let mut out = [acc, len].concat();
        for (&pos, &val) in &self.sites {
            put3(&mut out, pos);
            out.extend_from_slice(&val.to_le_bytes());
        }
        out
    }
    fn decode(b: &[u8]) -> Result<Self, String> {
        let acc = u64::from_le_bytes(b.get(..8).and_then(|s| s.try_into().ok()).ok_or("acc")?);
        let len = u64::from_le_bytes(b.get(8..16).and_then(|s| s.try_into().ok()).ok_or("len")?);
        let (mut rest, mut sites) = (&b[16..], BTreeMap::new());
        for _ in 0..len {
            let pos = take3(&mut rest).map_err(|_| "coord")?;
            let val: [u8; 8] = rest.get(..8).and_then(|s| s.try_into().ok()).ok_or("val")?;
            rest = &rest[8..];
            if sites.insert(pos, i64::from_le_bytes(val)).is_some() {
                return Err("dup coord".into());
            }
        }
        rest.is_empty()
            .then_some(Self { acc, sites })
            .ok_or("trailing".into())
    }
}

struct LedgerSys(&'static str, LedgerState);

impl Module for LedgerSys {
    fn id(&self) -> &'static str {
        self.0
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(Self(self.0, LedgerState::default()))
    }
}

fn enc(pos: [Coord; 3], delta: i64) -> Vec<u8> {
    let mut buf = Vec::with_capacity(32);
    put3(&mut buf, pos);
    buf.extend_from_slice(&delta.to_le_bytes());
    buf
}

fn dec(payload: &[u8]) -> Result<([Coord; 3], i64), String> {
    let mut rest = payload;
    let pos = take3(&mut rest).map_err(|_| "bad coord")?;
    let val: [u8; 8] = rest.try_into().map_err(|_| "bad delta len")?;
    Ok((pos, i64::from_le_bytes(val)))
}

impl System for LedgerSys {
    type Snapshot = LedgerState;
    fn name(&self) -> &'static str {
        self.0
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let mix = ctx.now_ms() ^ ctx.seed().rotate_left(7);
        let next = self.1.acc.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        self.1.acc = next.wrapping_add(mix ^ self.1.sites.len() as u64);
        ctx.changed();
        Wake::EveryTick
    }
    fn preflight_command(&self, _: u64, _: u64, payload: &[u8]) -> Result<(), String> {
        dec(payload).map(|_| ())
    }
    fn command(&mut self, _: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        let (pos, delta) = dec(payload)?;
        let e = self.1.sites.entry(pos).or_insert(0);
        *e = e.checked_add(delta).ok_or("overflow")?;
        let mix = u64::from(hash_bits(pos[0]) ^ hash_bits(pos[2])) ^ (*e as u64);
        self.1.acc = self.1.acc.wrapping_add(mix);
        Ok(e.to_le_bytes().to_vec())
    }
    fn snapshot(&self) -> LedgerState {
        self.1.clone()
    }
    fn save(&self) -> Vec<u8> {
        self.1.encode()
    }
    fn restore(&self, _: u32, bytes: &[u8]) -> Result<Self, String> {
        Ok(Self(self.0, LedgerState::decode(bytes)?))
    }
}

fn world(threads: usize) -> World {
    let mut set = ModuleSet::new();
    set.add(LedgerSys(SYS_A, LedgerState::default()));
    set.add(LedgerSys(SYS_B, LedgerState::default()));
    set.build(WorldConfig {
        tick_ms: 50,
        threads,
        seed: 0x6378_0044,
    })
    .unwrap()
}

fn cmd(
    player: u64,
    op: u64,
    expected_revision: u64,
    target: &str,
    pos: [Coord; 3],
    d: i64,
) -> RawCmd {
    let (target, payload) = (target.into(), enc(pos, d));
    RawCmd {
        player,
        op,
        expected_revision,
        target,
        payload,
    }
}

fn part(target: &str, expected_revision: u64, pos: [Coord; 3], d: i64) -> Part {
    Part {
        target: target.into(),
        expected_revision,
        payload: enc(pos, d),
    }
}

fn stale(expected: u64, actual: u64) -> CommandError {
    CommandError::Stale { expected, actual }
}

type Entry = (u64, u64, u64, &'static str, [Coord; 3], i64);

fn submit_at(w: &mut World, e: Entry, use_step: bool) -> (RawCmd, mw_runtime::Receipt) {
    let (dt, player, op, target, pos, d) = e;
    if use_step {
        for _ in 0..(dt / 50) {
            w.step().unwrap();
        }
    } else if dt > 0 {
        w.advance(dt).unwrap();
    }
    let c = cmd(player, op, w.revision(target).unwrap(), target, pos, d);
    let r = w.submit(c.clone()).unwrap();
    (c, r)
}

#[test]
fn journal_replay_matches_live_execution_and_persists_receipts() {
    let steps = [
        (0, 1, 1, SYS_A, [EDGE, -4, -EDGE], 11),
        (100, 2, 1, SYS_A, [EDGE + 5, 0, -EDGE + 3], 7),
        (150, 1, 2, SYS_B, [Coord::MAX - 9, 12, Coord::MIN + 9], -3),
        (200, 1, 3, SYS_A, [EDGE, -4, -EDGE], 4),
    ];
    let (mut live, mut replay, mut journal) = (world(1), world(2), Vec::new());
    for e in steps {
        let (c, r) = submit_at(&mut live, e, false);
        if e.0 > 0 {
            replay.advance(e.0).unwrap();
        }
        assert_eq!(replay.submit(c.clone()).unwrap(), r);
        journal.push((c, r));
    }
    let (live_digest, mut store) = (live.digest(), MemoryStore::default());
    assert_eq!(replay.digest(), live_digest);
    live.save(&mut store).unwrap();
    let mut restored = world(1);
    restored.load(&mut store).unwrap();
    for (c, exp) in &journal {
        assert_eq!(restored.submit(c.clone()), Ok(exp.clone()));
    }
    assert_eq!(restored.digest(), live_digest);
}

#[test]
fn idempotent_dedup_conflict_stale_and_out_of_order_rejection() {
    let mut w = world(1);
    let (p1, p2) = ([EDGE, 1, -EDGE], [EDGE, 1, -EDGE + 1]);
    assert_eq!(w.submit(cmd(1, 10, 5, SYS_A, p1, 3)), Err(stale(5, 0)));
    let first = w.submit(cmd(1, 10, 0, SYS_A, p1, 3)).unwrap();
    assert_eq!(w.submit(cmd(1, 10, 0, SYS_A, p1, 3)), Ok(first.clone()));
    for c in [
        cmd(1, 10, 0, SYS_A, p2, 3),
        cmd(1, 10, 0, SYS_B, p1, 3),
        cmd(1, 10, 1, SYS_A, p1, 3),
    ] {
        assert_eq!(w.submit(c), Err(CommandError::Conflict));
    }
    let before = w.digest();
    assert_eq!(w.submit(cmd(2, 1, 0, SYS_A, p1, 9)), Err(stale(0, 1)));
    assert_eq!(w.digest(), before);

    for i in 1..=1025_u64 {
        w.submit(cmd(7, i, i, SYS_A, p1, 1)).unwrap();
    }
    let retired = Err(CommandError::Rejected("操作编号已退役".into()));
    assert_eq!(w.submit(cmd(7, 1, 1, SYS_A, p1, 1)), retired);
    assert_eq!(w.submit(cmd(1, 10, 0, SYS_A, p1, 3)), Ok(first.clone()));
    let (mut store, mut loaded) = (MemoryStore::default(), world(1));
    w.save(&mut store).unwrap();
    loaded.load(&mut store).unwrap();
    assert_eq!(loaded.submit(cmd(7, 1, 1, SYS_A, p1, 1)), retired);
    assert_eq!(loaded.submit(cmd(1, 10, 0, SYS_A, p1, 3)), Ok(first));
}

#[test]
fn save_mid_stream_and_replay_tail_matches_continuous_run() {
    let prefix = [
        (50, 1, 1, SYS_A, [EDGE, 0, -EDGE], 10),
        (100, 2, 1, SYS_A, [-EDGE, 3, EDGE], 20),
    ];
    let tail = [
        (250, 1, 2, SYS_A, [EDGE, 0, -EDGE], -4),
        (500, 2, 2, SYS_B, [42, 0, 42 + HI_BIT], 15),
    ];
    let (mut continuous, mut first_cmd) = (world(1), None);
    for e in prefix.into_iter().chain(tail) {
        first_cmd.get_or_insert(submit_at(&mut continuous, e, false).0);
    }
    continuous.advance(300).unwrap();
    let (mut split, mut store) = (world(1), MemoryStore::default());
    for e in prefix {
        submit_at(&mut split, e, true);
    }
    split.save(&mut store).unwrap();
    let mut resumed = world(2);
    resumed.load(&mut store).unwrap();
    let rev_before = resumed.revision(SYS_A).unwrap();
    resumed.submit(first_cmd.unwrap()).unwrap();
    assert_eq!(resumed.revision(SYS_A), Some(rev_before));
    for e in tail {
        submit_at(&mut resumed, e, false);
    }
    resumed.advance(300).unwrap();
    assert_eq!(resumed.now_ms(), continuous.now_ms());
    assert_eq!(resumed.digest(), continuous.digest());
    for sys in [SYS_A, SYS_B] {
        let a = resumed.snapshot_of::<LedgerState>(sys);
        assert_eq!(a, continuous.snapshot_of::<LedgerState>(sys));
    }
}

#[test]
fn group_journal_replay_is_atomic_idempotent_and_far_coord_safe() {
    let mut w = world(1);
    let (pos_lo, pos_hi) = ([42, 0, -42], [42 + HI_BIT, 0, -42 - HI_BIT]);
    assert_ne!(hash_bits(pos_lo[0]), hash_bits(pos_hi[0]));
    let grp = |rb| GroupCmd {
        player: 3,
        op: 1,
        parts: vec![part(SYS_A, 0, pos_lo, 5), part(SYS_B, rb, pos_hi, 8)],
    };
    let before = w.digest();
    assert_eq!(w.submit_group(grp(9)), Err(stale(9, 0)));
    assert_eq!(w.digest(), before);

    let (ok, mut store) = (grp(0), MemoryStore::default());
    let first = w.submit_group(ok.clone()).unwrap();
    w.save(&mut store).unwrap();
    let mut reloaded = world(1);
    reloaded.load(&mut store).unwrap();
    assert_eq!(reloaded.submit_group(ok), Ok(first));

    let rev = reloaded.revision(SYS_A).unwrap();
    let mut bad_raw = cmd(4, 1, rev, SYS_A, pos_hi, 2);
    bad_raw.payload = vec![1, 2, 3];
    let r = reloaded.submit(bad_raw);
    assert!(matches!(r, Err(CommandError::Rejected(_))));
    assert_eq!(reloaded.revision(SYS_A), Some(rev));
    assert!(reloaded.submit(cmd(4, 1, rev, SYS_A, pos_hi, 2)).is_ok());
    let (_, st_a) = reloaded.snapshot_of::<LedgerState>(SYS_A).unwrap();
    assert_eq!(
        (st_a.sites.get(&pos_lo), st_a.sites.get(&pos_hi)),
        (Some(&5), Some(&2))
    );
}
