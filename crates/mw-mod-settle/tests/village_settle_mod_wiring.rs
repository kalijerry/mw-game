//! 模组层聚落与居民结算联动、编解码健壮性、步长无关确定性与远坐标隔离集成测试。

use mw_mod_settle::{
    catch_up_world, BaseDue, NoSteady, NoteKind, Policy, SettleModule, SettleSnapshot,
    SettleSystem, MANIFEST, SETTLE_ID,
};
use mw_runtime::{
    put3, take3, BuildError, Builder, Context, Coord, Module, ModuleSet, RawCmd, Reader, Stage,
    System, Wake, World, WorldConfig, Writer,
};
use std::collections::BTreeMap;

const EAST: u32 = 202;
const WEST: u32 = 303;
const EAST_POS: [Coord; 3] = [85_000_000_000, 72, -85_000_000_000];
const WEST_POS: [Coord; 3] = [-90_000_000_000, 64, 90_000_000_000];
type SiteSnap = Vec<(u32, [Coord; 3], u64, u64)>;

struct VillageBoard(BTreeMap<u32, ([Coord; 3], u64, u64)>);

impl VillageBoard {
    fn new(entries: &[(u32, [Coord; 3])]) -> Self {
        Self(entries.iter().map(|&(id, p)| (id, (p, 0, 0))).collect())
    }
}

impl System for VillageBoard {
    type Snapshot = SiteSnap;
    fn name(&self) -> &'static str {
        "base:villageboard"
    }
    fn stage(&self) -> Stage {
        Stage::Snapshot
    }
    fn first_wake(&self) -> Wake {
        Wake::EveryTick
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let mut any = false;
        for (_, ev) in ctx.events::<BaseDue>() {
            if let Some(s) = self.0.get_mut(&ev.base) {
                s.1 += 1;
                s.2 = ev.at_ms;
                any = true;
            }
        }
        if any {
            ctx.changed();
        }
        Wake::EveryTick
    }
    fn snapshot(&self) -> SiteSnap {
        self.0.iter().map(|(&id, &s)| (id, s.0, s.1, s.2)).collect()
    }
    fn save(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u32(self.0.len() as u32);
        for (&id, &(pos, wakes, last)) in &self.0 {
            let mut buf = Vec::new();
            put3(&mut buf, pos);
            w.u32(id).bytes(&buf).u64(wakes).u64(last);
        }
        w.finish()
    }
    fn restore(&self, ver: u32, bytes: &[u8]) -> Result<Self, String> {
        if ver != self.version() {
            return Err("bad version".into());
        }
        let mut r = Reader::new(bytes);
        let len = r.u32()? as usize;
        let mut map = BTreeMap::new();
        for _ in 0..len {
            let id = r.u32()?;
            let mut p = r.bytes()?;
            let pos = take3(&mut p).map_err(|_| "bad coord".to_string())?;
            map.insert(id, (pos, r.u64()?, r.u64()?));
        }
        if !r.is_empty() {
            return Err("trailing".into());
        }
        Ok(Self(map))
    }
}

struct VillageMod(Vec<(u32, [Coord; 3])>);
impl Module for VillageMod {
    fn id(&self) -> &'static str {
        "base:villageboard"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(VillageBoard::new(&self.0))
    }
}

fn build_world(policy: Policy, sites: &[(u32, [Coord; 3])], threads: usize) -> World {
    let mut set = ModuleSet::new();
    set.add(SettleModule::new(policy));
    set.add(VillageMod(sites.to_vec()));
    let cfg = WorldConfig {
        seed: 42,
        tick_ms: 50,
        threads,
    };
    set.build(cfg).unwrap()
}

fn submit_seq(w: &mut World, payloads: &[&str]) {
    let mut rev = w.revision(SETTLE_ID).unwrap_or(0);
    for (i, p) in payloads.iter().enumerate() {
        let cmd = RawCmd {
            target: SETTLE_ID.into(),
            player: 1,
            op: i as u64 + 1,
            expected_revision: rev,
            payload: p.as_bytes().to_vec(),
        };
        rev = w.submit(cmd).unwrap().revision;
    }
}

#[test]
fn manifest_and_village_settle_wiring_handles_wake_overwrite_and_notes() {
    assert_eq!(MANIFEST.id, "settle");
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());
    assert!(MANIFEST.namespaces.contains(&"settle"));
    assert!(MANIFEST.domains.contains(&SETTLE_ID));

    let sites = [(101, [12, 68, -24]), (EAST, EAST_POS)];
    let mut w = build_world(
        Policy {
            max_settle_ms: 20_000,
        },
        &sites,
        1,
    );
    submit_seq(
        &mut w,
        &[
            "policy 50000",
            "touch 101",
            "touch 202",
            "schedule 101 800",
            "schedule 101 250",
            "schedule 202 600",
            "record 101 100 2 0 0",
            "note 101 order_done 3 4",
            "note 101 order_done 3 6",
            "note 202 starved 5 1",
        ],
    );
    let (_, pre) = w.snapshot::<SettleSnapshot>().unwrap();
    assert_eq!(
        (pre.max_settle_ms, pre.pending_wakeups, pre.note_count),
        (50_000, 2, 2)
    );

    w.advance(300).unwrap();
    let (_, ms) = w.snapshot::<SettleSnapshot>().unwrap();
    let (_, mv) = w.snapshot::<SiteSnap>().unwrap();
    assert_eq!((ms.pending_wakeups, ms.due_dispatched), (1, 1));
    assert_eq!((mv[0].2, mv[0].3, mv[1].2), (1, 250, 0));

    w.advance(600).unwrap();
    let (_, ps) = w.snapshot::<SettleSnapshot>().unwrap();
    let (_, pv) = w.snapshot::<SiteSnap>().unwrap();
    assert_eq!(
        (ps.pending_wakeups, ps.due_dispatched, ps.bases.len()),
        (0, 2, 2)
    );
    assert_eq!((pv[0].2, pv[1].2, pv[1].3, pv[1].1), (1, 1, 600, EAST_POS));

    let mut direct = SettleSystem::with_policy(Policy::default());
    direct.command(10, b"note 101 order_done 3 4").unwrap();
    direct.command(20, b"note 101 order_done 3 6").unwrap();
    direct.command(30, b"note 101 store_full 4 2").unwrap();
    let rep = direct.report();
    assert_eq!(rep.notes.len(), 2);
    assert_eq!(
        (rep.notes[0].kind, rep.notes[0].count, rep.notes[0].amount),
        (NoteKind::OrderDone, 2, 10)
    );
    assert_eq!(rep.notes[1].kind, NoteKind::StoreFull);
}

#[test]
fn settle_save_restore_roundtrip_and_rejects_corrupt_or_truncated_payloads() {
    let mut sys = SettleSystem::with_policy(Policy {
        max_settle_ms: 9_000,
    });
    sys.command(0, b"touch 101").unwrap();
    sys.command(50, b"schedule 101 400").unwrap();
    sys.command(50, b"record 101 120 3 1 0").unwrap();
    sys.command(50, b"note 101 power_lost 7 2").unwrap();
    sys.command(60, b"note 101 power_back 7 2").unwrap();

    let saved = sys.save();
    let snap = sys.snapshot();
    let back = sys.restore(sys.version(), &saved).unwrap();
    assert_eq!(back.save(), saved);
    assert_eq!(back.snapshot(), snap);

    let ver = sys.version();
    assert!(sys.restore(0, &saved).is_err());
    assert!(sys.restore(ver + 1, &saved).is_err());
    assert!(sys.restore(ver, &[]).is_err());
    assert!(sys.restore(ver, &saved[..saved.len() / 2]).is_err());
    assert!(sys.restore(ver, &saved[..saved.len() - 1]).is_err());
    let mut trailing = saved.clone();
    trailing.push(0xAA);
    assert!(sys.restore(ver, &trailing).is_err());

    let mut bad = Writer::new();
    bad.u64(0)
        .u64(0)
        .bytes(&[2, b'D'])
        .bytes(&[1, b'S'])
        .bytes(&[1, b'R'])
        .u32(0)
        .u32(0);
    assert!(sys.restore(ver, &bad.finish()).is_err());

    let invalid: [&[u8]; 8] = [
        &[0xFF, 0xFE],
        b"",
        b"unknown 1",
        b"schedule 101 50",
        b"record 101 100 4 1 0",
        b"record 101 200 4 2 0",
        b"record 101 200 4 0 2",
        b"note 101 bad_kind 1 1",
    ];
    for p in invalid {
        assert!(sys.command(60, p).is_err());
    }
    assert_eq!(sys.save(), saved);
    assert_eq!(sys.snapshot(), snap);
}

#[test]
fn step_size_independent_determinism_and_far_coord_isolation() {
    let policy = Policy {
        max_settle_ms: 50_000,
    };
    let sites = [(EAST, EAST_POS), (WEST, WEST_POS)];
    let setup = |threads: usize| {
        let mut w = build_world(policy, &sites, threads);
        submit_seq(
            &mut w,
            &[
                "touch 202",
                "touch 303",
                "schedule 202 350",
                "schedule 303 950",
                "record 202 50 1 0 0",
                "record 303 50 1 0 0",
            ],
        );
        w
    };
    let mut single = setup(1);
    single.advance(1_200).unwrap();
    let mut chunked = setup(2);
    for _ in 0..4 {
        chunked.advance(300).unwrap();
    }
    let mut stepped = setup(4);
    for _ in 0..24 {
        stepped.step().unwrap();
    }
    let mut catchup = setup(1);
    let out = catch_up_world(&mut catchup, policy, 0, 1_200, 64, NoSteady).unwrap();
    assert!(out.progress.done && !out.dormant);

    let d = single.digest();
    let s = single.snapshot::<SettleSnapshot>().unwrap().1.clone();
    let v = single.snapshot::<SiteSnap>().unwrap().1.clone();
    for other in [&chunked, &stepped, &catchup] {
        assert_eq!((other.now_ms(), other.digest()), (1_200, d));
        assert_eq!(other.snapshot::<SettleSnapshot>().unwrap().1, &s);
        assert_eq!(other.snapshot::<SiteSnap>().unwrap().1, &v);
    }

    let mut iso = setup(1);
    iso.advance(500).unwrap();
    let (_, snap) = iso.snapshot::<SiteSnap>().unwrap();
    assert_eq!(snap[0], (EAST, EAST_POS, 1, 350));
    assert_eq!(snap[1], (WEST, WEST_POS, 0, 0));

    let board = VillageBoard::new(&sites);
    let back = board.restore(board.version(), &board.save()).unwrap();
    assert_eq!(back.snapshot()[0].1, EAST_POS);
    assert_eq!(back.snapshot()[1].1, WEST_POS);
}
