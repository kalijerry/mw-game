//! `network` 侧联机工厂接线契约集成测试。
//! 覆盖机器窗口与差量同步编解码、工业时钟步长无关确定性、区域隔离、
//! 缺料/超限/过期修订拒收及 64 位 [`Coord`] 绑定与设置解析确定性。
//! 无墙钟、无线程、无真实网络、无文件 I/O、无 `unsafe`。

use mw_coord::Coord;
use mw_factory_host::{
    Industry, MachineWindow as MW, OutageRow, PowerFeed, RecipeRow, SideTank, WindowState,
};
use mw_mod_factory::{
    apply_in, check_in, decode_bind, encode_bind, faces_item, filter_item, limit_item, parse_faces,
    parse_filter, parse_limit, parse_recipe, recipe_item, remote_order, FactoryOp, FactoryRead,
    FactoryStage, Intent, Kind, RemoteError as RE, FACTORY_ID, HAND,
};
use mw_runtime::action::{Place, Reject as Rj, ResKey, Scope, Stage};
use mw_world::{BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry, World};
use std::collections::BTreeMap;

const FAR_A: [Coord; 3] = [1_000_000_000_000, 64, -900_000_000_000];
const FAR_B: [Coord; 3] = [-1_000_000_000_000, 64, 900_000_000_000];
const POWER: [Coord; 3] = [FAR_A[0] + 1, FAR_A[1] + 1, FAR_A[2] + 2];
const CABLE: [Coord; 3] = [FAR_A[0] + 2, FAR_A[1] + 1, FAR_A[2] + 2];
const MILL: [Coord; 3] = [FAR_A[0] + 3, FAR_A[1] + 1, FAR_A[2] + 2];

fn bp([x, y, z]: [Coord; 3]) -> BlockPos {
    BlockPos::new(x, y, z)
}

fn factory_blocks() -> Registry {
    use mw_packs::{builtin, BlockStage as S};
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    let keep = ["machine", "logistics", "structure", "power", "fluidfield"];
    let ordered = builtin()
        .manifests()
        .into_iter()
        .filter(|m| keep.contains(&m.id))
        .collect();
    let plan = mw_runtime::PackPlan { ordered };
    for s in [S::Foundation, S::Structures, S::Tail] {
        builtin()
            .register_blocks_at(&plan, s, &mut blocks)
            .expect("register");
    }
    blocks
}

fn build_line(blocks: &Registry) -> Industry {
    let [cx, cy, cz] = FAR_A.map(|v| v.div_euclid(16));
    let (mut chunk, mut evs) = (Chunk::default(), Vec::new());
    let spec = [
        (POWER, "base:generator"),
        (CABLE, "base:cable_t1"),
        (MILL, "base:crusher"),
    ];
    for (p, name) in spec {
        let id = blocks.lookup(name).expect(name);
        let [lx, ly, lz] = p.map(|v| v.rem_euclid(16) as u8);
        chunk.set(LocalPos::new(lx, ly, lz), id);
        evs.push(mw_world::WorldEvent::BlockChanged {
            pos: bp(p),
            old: mw_world::AIR,
            new: id,
        });
    }
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(cx, cy, cz), chunk);
    let mut ind = Industry::new(blocks).expect("init industry");
    let _ = ind.apply(&world, &evs);
    assert_eq!(ind.add_fuel(bp(POWER), "coal", 10), 10);
    let coal = ind.items().id("coal").expect("coal").0;
    let n = ind.with_machine(bp(MILL), |m| m.input.insert(coal, 12));
    assert_eq!(n, Some(12));
    ind
}

fn make_window() -> MW {
    let (coal, pow) = ("coal".to_owned(), "powder_coal".to_owned());
    MW {
        rev: 42,
        state: WindowState::Running,
        reason: 0,
        reason_item: String::new(),
        missing: vec![],
        progress: (250, 1_000),
        energy: 7_500,
        inputs: vec![(coal.clone(), 9)],
        outputs: vec![(pow.clone(), 3)],
        generator: None,
        recipes: vec![RecipeRow {
            id: 7,
            inputs: vec![(coal, 1)],
            outputs: vec![(pow, 1)],
            fluid_inputs: vec![],
            fluid_outputs: vec![],
        }],
        choice: Some(7),
        must_pick: true,
        valve: Some((120, 100, 500)),
        meter: None,
        outages: Some(vec![OutageRow {
            age_ms: 500,
            pos: FAR_A,
            blackout: true,
        }]),
        pumped: None,
        feed: PowerFeed::Cable,
        faces: 6,
        tanks: vec![SideTank {
            output: false,
            fluid: "water".into(),
            amount: 250,
            capacity: 1_000,
        }],
        page: b"p\tdemo\n".to_vec(),
        process: None,
    }
}

#[test]
fn machine_window_and_stage_codec_sync_and_reject_bad_payloads() {
    let win = make_window();
    let wire = win.encode();
    assert_eq!((wire == win.encode(), MW::decode(&wire)), (true, Ok(win)));
    let (mut bv, mut bs, mut bt) = (wire.clone(), wire.clone(), wire.clone());
    (bv[0], bs[1]) = (0xFF, 9);
    bt.push(0xAA);
    let bad_w = [&bv[..], &bs, &wire[..wire.len() - 1], &bt];
    assert!(bad_w.into_iter().all(|b| MW::decode(b).is_err()));

    let stage = FactoryStage::haul(FAR_A, FAR_B);
    let sw = stage.encode();
    assert_eq!(FactoryStage::decode(&sw), Ok(stage));
    let (mut sv, mut st, mut sm) = (sw.clone(), sw.clone(), sw.clone());
    sv[0] = 99;
    st.push(0);
    sm[1..5].copy_from_slice(&u32::MAX.to_le_bytes());
    let bad_s = [&sv[..], &sw[..sw.len() - 1], &st, &sm];
    assert!(bad_s.into_iter().all(|b| FactoryStage::decode(b).is_err()));
}

#[test]
fn industry_clock_is_step_size_independent_at_far_coord64() {
    let blocks = factory_blocks();
    let (mut whole, mut split) = (build_line(&blocks), build_line(&blocks));
    let coal = whole.items().id("coal").expect("coal").0;
    let powder = whole.items().id("powder_coal").expect("powder_coal").0;
    let t0 = whole.now_ms();
    [0.0, -1.0, f32::NAN]
        .into_iter()
        .for_each(|d| whole.tick(d));
    whole.advance_shop(0).expect("zero step");
    assert_eq!(whole.now_ms(), t0);

    whole.advance_shop(10_000).expect("whole");
    for step in [350_u64, 2_650, 2_000, 50, 4_950] {
        split.advance_shop(step).expect("split");
    }
    let snap = |i: &Industry| {
        i.read_machine(bp(MILL), |m| (m.input.count(coal), m.output.count(powder)))
            .expect("mill")
    };
    let (ws, ss) = (snap(&whole), snap(&split));
    assert_eq!((whole.now_ms(), ws), (split.now_ms(), ss));
    assert!(ws.1 > 0, "十秒内应产出煤粉，实际={ws:?}");
}

struct ScopedView {
    rev: u64,
    rooms: BTreeMap<(u8, [Coord; 3], String), u32>,
    recipes: BTreeMap<[Coord; 3], Vec<u32>>,
}

impl FactoryRead for ScopedView {
    fn rev(&self) -> u64 {
        self.rev
    }
    fn room(&self, k: Kind, p: [Coord; 3], item: &str) -> Option<u32> {
        self.rooms.get(&(k.code(), p, item.to_owned())).copied()
    }
    fn offers(&self, p: [Coord; 3], recipe: Option<u32>) -> bool {
        let has = |l: &Vec<u32>| recipe.is_none_or(|id| l.contains(&id));
        self.recipes.get(&p).is_some_and(has)
    }
}

#[test]
fn factory_domain_isolates_regions_and_rejects_shortage_and_overflow() {
    let rooms = BTreeMap::from([
        ((Kind::Insert.code(), FAR_A, "coal".into()), 4),
        ((Kind::Insert.code(), FAR_B, "coal".into()), 4),
        ((Kind::Take.code(), FAR_A, "powder_coal".into()), 0),
    ]);
    let recipes = BTreeMap::from([(FAR_A, vec![7])]);
    let mut view = ScopedView {
        rev: 5,
        rooms,
        recipes,
    };
    let mk = |expect_rev, kind, pos, item: &str, n| Intent {
        expect_rev,
        op: FactoryOp {
            kind,
            pos,
            item: item.into(),
            n,
        },
    };
    let stale = Rj::Stale {
        scope: Scope::whole(FACTORY_ID),
        expected: 9,
        actual: 5,
    };
    assert_eq!(
        check_in(&view, &mk(Some(9), Kind::Insert, FAR_A, "coal", 2)),
        Err(stale)
    );
    let inv = [
        mk(Some(5), Kind::Insert, FAR_A, "coal", 0),
        mk(Some(5), Kind::Haul, FAR_A, "coal", 1),
    ];
    assert!(inv
        .iter()
        .all(|i| matches!(check_in(&view, i), Err(Rj::Invalid(_)))));
    for m in [
        mk(Some(5), Kind::Insert, POWER, "coal", 1),
        mk(Some(5), Kind::Take, FAR_A, "powder_coal", 1),
    ] {
        assert_eq!(check_in(&view, &m), Err(Rj::Missing));
    }

    let capped = check_in(&view, &mk(Some(5), Kind::Insert, FAR_A, "coal", 10)).unwrap();
    let e0 = &capped.ledger.0[0];
    assert_eq!(
        (capped.plan.op.n, e0.1, e0.2),
        (4, Place::Machine(FAR_A), 4)
    );
    let mut stage = FactoryStage::default();
    apply_in(&view, &mut stage, &capped.plan).unwrap();
    let no_room = Rj::NoSpace {
        key: ResKey::plain("coal"),
        short: 4,
    };
    assert_eq!(apply_in(&view, &mut stage, &capped.plan), Err(no_room));
    let other = check_in(&view, &mk(Some(5), Kind::Insert, FAR_B, "coal", 3)).unwrap();
    assert!(apply_in(&view, &mut stage, &other.plan).is_ok());

    view.rooms
        .insert((Kind::Insert.code(), FAR_A, "coal".into()), 0);
    let full = Rj::NoSpace {
        key: ResKey::plain("coal"),
        short: 3,
    };
    assert_eq!(
        check_in(&view, &mk(Some(5), Kind::Insert, FAR_A, "coal", 3)),
        Err(full)
    );
    let r = check_in(
        &view,
        &mk(Some(5), Kind::Choose, FAR_A, &recipe_item(Some(7)), 1),
    );
    assert!(r.unwrap().ledger.0.is_empty());
}

#[test]
fn far_coord64_factory_specs_and_remote_binding_determinism() {
    for pos in [FAR_A, FAR_B, [Coord::MAX, -3, Coord::MIN]] {
        let b = encode_bind(pos);
        assert_eq!(decode_bind(&b), Some(pos));
        assert_eq!(decode_bind(&b[..b.len() - 1]), None);
        assert_eq!(decode_bind(&[b.as_slice(), &[0]].concat()), None);
    }
    let f = [
        FAR_A[0] as f64 + 0.5,
        FAR_A[1] as f64,
        FAR_A[2] as f64 + 0.5,
    ];
    let ok = remote_order(Some(FAR_A), FAR_A, f, "iron", 8);
    assert_eq!(ok.as_deref(), Ok("route:order:iron:8"));
    let out = [f[0] + 64.1, f[1], f[2]];
    let errs = [
        (None, f, "iron", RE::NotBound),
        (Some(FAR_B), f, "iron", RE::OtherDesk),
        (Some(FAR_A), out, "iron", RE::OutOfZone),
        (Some(FAR_A), f, "a:b", RE::BadCount),
    ];
    for (bound, pl, item, exp) in errs {
        assert_eq!(remote_order(bound, FAR_A, pl, item, 1), Err(exp));
    }
    assert_eq!(parse_faces(&faces_item(6)), Some(6));
    assert_eq!(parse_faces("faces:4096"), None);
    assert_eq!(parse_recipe(&recipe_item(None)), Some(None));
    assert_eq!(parse_recipe(&recipe_item(Some(19))), Some(Some(19)));
    assert_eq!(parse_limit(&limit_item(32)), Some(32));
    assert_eq!(parse_filter(&filter_item(&["coal"])), Some(vec!["coal"]));
    let (h_in, h_ch) = (Kind::Insert.code() | HAND, Kind::Choose.code() | HAND);
    assert_eq!(Kind::from_wire(h_in), Some((Kind::Insert, true)));
    assert_eq!(Kind::from_wire(h_ch), None);
}
