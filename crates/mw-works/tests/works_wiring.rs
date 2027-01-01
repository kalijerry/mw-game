//! Cross-module wiring integration tests for `mw-works`.

use std::collections::BTreeMap;

use mw_works::capsule::CAPSULES;
use mw_works::{
    split, Berth, Block, DeskState, Floor, Io, Named, Net, Step, Stop, Trips, Works, Yard,
    CHANNELS, DESK_POWER, PACKER_POWER, QTYS, UNPACKER_POWER,
};
use mw_world::{BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, Registry, World};

const ORE: u32 = 1;
const PLATE: u32 = 2;
const MOTOR: u32 = 3;
const T5: &str = CAPSULES[0].0;
fn p(x: i64, y: i64, z: i64) -> BlockPos {
    BlockPos::new(x, y, z)
}
fn step(i: &[(u32, u64)], o: (u32, u64)) -> Step {
    Step {
        inputs: i.into(),
        outputs: vec![o],
        fluids_in: vec![],
        fluids_out: vec![],
        ms: 1_000,
        units: 1,
    }
}
fn floor(terminal: BlockPos, gate: BlockPos, steps: Vec<Step>) -> Floor {
    Floor {
        terminal,
        steps,
        busy: false,
        stuck: false,
        feeds: vec![gate],
        takes: vec![gate],
    }
}
fn setup(items: &[(BlockPos, usize)]) -> (World, Works, [BlockId; 5]) {
    let mut r = Registry::new();
    let air = r.lookup("base:air").unwrap();
    let mut a = |k| r.register(BlockDef::solid(k, 0)).unwrap();
    let ids = [
        air,
        a("base:works_desk"),
        a("base:works_gate"),
        a("base:bulk_packer"),
        a("base:bulk_unpacker"),
    ];
    let (mut w, mut wk) = (World::new(), Works::new(&r));
    put(
        &mut w,
        &mut wk,
        &items
            .iter()
            .map(|&(pos, k)| (pos, ids[k]))
            .collect::<Vec<_>>(),
    );
    (w, wk, ids)
}
fn put(w: &mut World, wk: &mut Works, items: &[(BlockPos, BlockId)]) {
    for &(pos, id) in items {
        if w.chunk(pos.chunk()).is_none() {
            w.insert_chunk(pos.chunk(), Chunk::default());
        }
        w.set_block(pos, id);
    }
    let ev = w.drain_events();
    wk.apply(w, &ev);
}

struct MockIo(BTreeMap<u32, u64>, bool);
impl Io for MockIo {
    fn stock(&mut self, _: BlockPos, i: u32) -> u64 {
        *self.0.get(&i).unwrap_or(&0)
    }
    fn take(&mut self, _: BlockPos, g: &BTreeMap<u32, u64>) -> bool {
        if g.iter().any(|(i, n)| self.stock(p(0, 0, 0), *i) < *n) {
            return false;
        }
        for (i, n) in g {
            *self.0.get_mut(i).unwrap() -= n;
        }
        true
    }
    fn give(&mut self, _: BlockPos, i: u32, n: u64) -> u64 {
        *self.0.entry(i).or_default() += n;
        n
    }
    fn fill(&mut self, _: BlockPos, _: u32, n: u64) -> u64 {
        if self.1 {
            n
        } else {
            0
        }
    }
    fn collect(&mut self, _: BlockPos) -> Vec<(u32, u64)> {
        vec![]
    }
    fn restock(&mut self, _: BlockPos, _: u32, _: u64) -> bool {
        false
    }
}

struct MemYard(Vec<Berth>, BTreeMap<String, u64>, Named);
impl Yard for MemYard {
    fn berths(&mut self) -> Vec<Berth> {
        self.0.clone()
    }
    fn spare(&mut self, _: &Stop, k: &str) -> u64 {
        *self.1.get(k).unwrap_or(&0)
    }
    fn step(&mut self, _: &Stop, take: Named, give: Named, _: &Trips) -> bool {
        for (k, n) in take {
            *self.1.get_mut(&k).unwrap() -= n;
        }
        for (k, n) in give {
            *self.1.entry(k).or_default() += n;
        }
        true
    }
    fn ask(&mut self, _: &Stop, goods: Named, _: &Trips) {
        self.2 = goods;
    }
}

#[test]
fn site_views_channels_chunk_load_and_spill() {
    let (d, g, pk, unp) = (p(0, 64, 0), p(1, 64, 0), p(2, 64, 0), p(3, 64, 0));
    let (mut w, mut wk, ids) = setup(&[(d, 1), (g, 2), (pk, 3), (unp, 4)]);
    let dem: BTreeMap<_, _> = wk.demands().into_iter().collect();
    assert!(
        dem.len() == 3
            && dem[&d] == DESK_POWER
            && dem[&pk] == PACKER_POWER
            && dem[&unp] == UNPACKER_POWER
    );
    assert!(wk.channel(pk).is_none());
    wk.set_power(pk, true);
    (0..CHANNELS).for_each(|_| assert!(wk.next_channel(pk)));
    assert_eq!(wk.channel(pk), Some(0));
    assert!(wk.depot_view(d).is_none() && wk.depot_view(g).is_none());
    wk.set_asks(BTreeMap::from([(pk, BTreeMap::from([(ORE, 9)]))]));
    let pv = wk.depot_view(pk).unwrap();
    assert!(pv.packer && pv.powered && pv.channel == 1 && pv.asks == [(ORE, 9)]);
    let far = p(32, 64, 0);
    let mut c = Chunk::default();
    c.set(far.local(), ids[2]);
    w.insert_chunk(far.chunk(), c);
    let ev = w.drain_events();
    wk.apply(&w, &ev);
    assert_eq!(wk.block(far), Some(Block::Gate));
    put(&mut w, &mut wk, &[(far, ids[0])]);
    assert!(wk.block(far).is_none());
    wk.set_power(d, true);
    assert!(wk.place(d, PLATE));
    let fl = floor(p(4, 64, 0), g, vec![step(&[(ORE, 1)], (PLATE, 1))]);
    let net = Net {
        desk: d,
        floors: vec![fl],
        scheduled: true,
    };
    let mut io = MockIo(BTreeMap::from([(ORE, 20)]), false);
    (0..2).for_each(|_| wk.tick(std::slice::from_ref(&net), &BTreeMap::new(), &mut io));
    assert!(io.0[&ORE] < 20 && wk.take_spilled().is_empty());
    put(&mut w, &mut wk, &[(g, ids[0])]);
    let sp = wk.take_spilled();
    assert!(sp[0].0 == g && io.0[&ORE] + sp[0].1[&ORE] == 20 && wk.take_spilled().is_empty());
}

#[test]
fn desk_view_states_paging_landed_and_due_determinism() {
    let (d1, d2, g, t) = (p(0, 64, 0), p(1, 64, 0), p(2, 64, 0), p(3, 64, 0));
    let (_, mut wk, _) = setup(&[(d1, 1), (d2, 1), (g, 2)]);
    wk.set_power(d1, true);
    wk.set_power(d2, true);
    let mut io = MockIo(BTreeMap::new(), true);
    let mut net = Net {
        desk: d1,
        floors: vec![],
        scheduled: true,
    };
    wk.tick(std::slice::from_ref(&net), &BTreeMap::new(), &mut io);
    assert_eq!(wk.desk_view(d1).unwrap().state, DeskState::NoFloor);
    assert_eq!(wk.desk_view(d2).unwrap().state, DeskState::Spare);
    net.floors = vec![floor(
        t,
        g,
        (10..17).map(|o| step(&[(ORE, 1)], (o, 1))).collect(),
    )];
    (0..2).for_each(|_| wk.tick(std::slice::from_ref(&net), &BTreeMap::new(), &mut io));
    let v0 = wk.desk_view(d1).unwrap();
    assert!(v0.state == DeskState::Idle && v0.more && v0.choices.len() == 6);
    assert!(wk.next_page(d1) && wk.desk_view(d1).unwrap().choices == [16]);
    assert!(wk.place(d1, MOTOR) && wk.desk_view(d1).unwrap().state == DeskState::NoMaker);
    assert!(wk.can_cancel(d1) && wk.cancel(d1) && wk.place(d1, 10));
    wk.tick(std::slice::from_ref(&net), &BTreeMap::new(), &mut io);
    assert_eq!(wk.desk_view(d1).unwrap().state, DeskState::Short);
    wk.landed(d1, &BTreeMap::from([(ORE, 1)]));
    assert!(
        wk.shorts(d1).next().is_none() && wk.desk_view(d1).unwrap().state == DeskState::Running
    );
    (0..QTYS.len()).for_each(|_| assert!(wk.next_qty(d1)));
    assert_eq!(wk.desk_view(d1).unwrap().qty, QTYS[0]);

    let run = |ms: u64| {
        let (_, mut wk, _) = setup(&[(d1, 1), (g, 2)]);
        wk.set_power(d1, true);
        assert!(wk.place(d1, PLATE));
        let fl = floor(t, g, vec![step(&[(ORE, 1)], (PLATE, 1))]);
        let net = Net {
            desk: d1,
            floors: vec![fl],
            scheduled: false,
        };
        let mut io = MockIo(BTreeMap::from([(ORE, 10)]), true);
        for _ in 0..(25_000 / ms) {
            (0..wk.due(ms))
                .for_each(|_| wk.tick(std::slice::from_ref(&net), &BTreeMap::new(), &mut io));
        }
        (io.0, wk.save(&|i| Some(format!("base:i{i}"))))
    };
    assert_eq!(setup(&[]).1.due(1_000), 0);
    assert_eq!(run(250), run(1_000));
}

#[test]
fn corrupt_save_64bit_coords_shell_dedup_and_cyclic_split() {
    let nm = |i| Some(format!("base:i{i}"));
    let id = |k: &str| k.strip_prefix("base:i").and_then(|n| n.parse().ok());
    let (bd, bpk) = (
        p(5_000_000_000, 64, -5_000_000_000),
        p(5_000_000_001, 64, -5_000_000_000),
    );
    let (_, mut wk, _) = setup(&[(bd, 1), (bpk, 3)]);
    wk.set_power(bd, true);
    assert!(wk.place(bd, PLATE));
    let bytes = wk.save(&nm);
    let (mut bv, mut tr) = (bytes.clone(), bytes.clone());
    (bv[0], _) = (99, tr.push(0));
    let mut probe = wk.clone();
    for bad in [&bv[..], &tr[..], &bytes[..bytes.len() - 1]] {
        assert!(probe.load(bad, &id).is_err() && probe.save(&nm) == bytes);
    }
    assert!(probe.load(&bytes, &|_| None).is_ok() && probe.block(bd) == Some(Block::Desk));
    assert!(probe.desk_view(bd).unwrap().orders.is_empty());

    let st = |d: &str, pos| Stop { dim: d.into(), pos };
    let b = |at, packer, net, wants| Berth {
        at,
        packer,
        channel: 0,
        net,
        routed: false,
        wants,
    };
    let (from, to) = (st("f", bpk), st("m", p(-5_000_000_000, 64, 5_000_000_000)));
    let mut y = MemYard(
        vec![
            b(from.clone(), true, bpk, vec![]),
            b(to.clone(), false, to.pos, vec![(T5.into(), 2)]),
            b(st("m", bd), false, to.pos, vec![(T5.into(), 2)]),
        ],
        BTreeMap::from([(T5.into(), 1)]),
        vec![],
    );
    let mut trips = Trips::default();
    trips.tick(0, &mut y);
    assert!(trips.all().is_empty() && y.2 == [(T5.into(), 2)]);
    y.0[1].wants = vec![("ore".into(), 300)];
    y.0.pop();
    y.1.insert("ore".into(), 300);
    trips.tick(0, &mut y);
    let enc = trips.encode();
    let round = Trips::decode(&enc).unwrap();
    assert!(round.all()[0].from == from && round.all()[0].to == to);
    let mut bt = enc.clone();
    bt[0] = 99;
    assert!(Trips::decode(&bt).is_err() && Trips::decode(&enc[..3]).is_err());

    let fl = [
        floor(
            p(0, 64, 0),
            p(0, 64, 1),
            vec![step(&[(PLATE, 1)], (MOTOR, 1))],
        ),
        floor(
            p(1, 64, 0),
            p(1, 64, 1),
            vec![step(&[(MOTOR, 1)], (PLATE, 1))],
        ),
    ];
    assert!(split(MOTOR, 4, &fl, &mut |_| 0)
        .unwrap()
        .short
        .contains_key(&MOTOR));
    assert!(split(MOTOR, 0, &fl, &mut |_| 0).unwrap().tasks.is_empty());
}
