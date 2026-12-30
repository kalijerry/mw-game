//! 工厂模组接线集成测试：域注册与联动、规格与差量编解码校验、步长确定性与远坐标隔离。

use mw_mod_factory::frequency::{self as fq, Command as FC, Hand as FH, Visit as FV};
use mw_mod_factory::{
    apply_in, check_in, compartment_spec as cs, cover_item, cover_item_key, decode_bind,
    decode_program, encode_bind, encode_program, inline_item, launch_item, parse_cover,
    parse_inline, parse_launch, parse_regulate, parse_route, parse_switch, regulate_item,
    remote_order, switch_item, CoverSpec, CoverWant, FactoryDomain, FactoryOp, FactoryRead,
    FactoryStage, InlineWant, Intent, Kind, LaunchOrder, RemoteError, RouteAdd, RouteOp,
    FACTORY_ID, HAND, MANIFEST, PROGRAM_BYTES_MAX, PROGRAM_LINES_MAX, PROGRAM_MAGIC, REGULATE_MAX,
    ZONE_RADIUS,
};
use mw_runtime::action::{Domain, Place, Reject, Scope, Stage};
use mw_runtime::Coord;

const FAR_A: [Coord; 3] = [1_000_000_000_006, 20, -2_000_000_000_000];
const FAR_B: [Coord; 3] = [-1_500_000_000_005, -64, 3_000_000_000_007];
const NEAR: [Coord; 3] = [1, 2, 3];
const EXTREME: [Coord; 3] = [Coord::MAX, -3, Coord::MIN];

struct SiteView {
    rev: u64,
    room: u32,
}

impl FactoryRead for SiteView {
    fn rev(&self) -> u64 {
        self.rev
    }
    fn room(&self, k: Kind, pos: [Coord; 3], item: &str) -> Option<u32> {
        let known = matches!(pos, FAR_A | FAR_B | NEAR | EXTREME);
        let ok = matches!(k, Kind::Insert | Kind::Fuel | Kind::Take | Kind::Withdraw);
        (known && ok && !item.is_empty()).then_some(self.room)
    }
    fn offers(&self, pos: [Coord; 3], r: Option<u32>) -> bool {
        matches!(pos, FAR_A | FAR_B | NEAR) && r.is_none_or(|id| id == 11)
    }
    fn usable(&self, pos: [Coord; 3]) -> bool {
        matches!(pos, FAR_A | NEAR)
    }
    fn machine_block(&self, pos: [Coord; 3]) -> Option<u32> {
        matches!(pos, FAR_A | FAR_B | NEAR).then_some(42)
    }
    fn check_configuration(&self, pos: [Coord; 3], s: &str) -> Result<(), Reject> {
        if !matches!(pos, FAR_A | FAR_B | NEAR) {
            return Err(Reject::Missing);
        }
        let ok = parse_cover(s).is_some()
            || parse_inline(s).is_some()
            || parse_regulate(s).is_some()
            || parse_launch(s).is_some()
            || parse_switch(s).is_some()
            || cs::parse(s).is_some()
            || parse_route(s).is_some();
        ok.then_some(()).ok_or(Reject::Invalid("不支持的配置"))
    }
}

fn it(kind: Kind, pos: [Coord; 3], item: impl Into<String>, n: u32) -> Intent {
    let item = item.into();
    Intent {
        expect_rev: None,
        op: FactoryOp { kind, pos, item, n },
    }
}
fn apply(v: &SiteView, s: &mut FactoryStage, req: &Intent) {
    let c = check_in(v, req).unwrap();
    apply_in(v, s, &c.plan).unwrap();
}

#[test]
fn manifest_wire_flags_and_borrowed_domain_wiring() {
    assert_eq!(
        (MANIFEST.id, MANIFEST.namespaces),
        ("factory", ["factory"].as_slice())
    );
    assert!(MANIFEST.domains == [FACTORY_ID] && FactoryDomain::ID == FACTORY_ID);
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());

    for k in [Kind::Insert, Kind::Fuel, Kind::Take, Kind::Withdraw] {
        assert_eq!(Kind::from_wire(k.code()), Some((k, false)));
        assert_eq!(Kind::from_wire(k.code() | HAND), Some((k, true)));
    }
    for k in [
        Kind::Choose,
        Kind::Use,
        Kind::Configure,
        Kind::Upgrade,
        Kind::Haul,
    ] {
        assert_eq!(Kind::from_wire(k.code()), Some((k, false)));
        assert!(Kind::from_wire(k.code() | HAND).is_none());
    }
    assert!(Kind::from_wire(9).is_none() && Kind::from_wire(9 | HAND).is_none());

    let v = SiteView { rev: 12, room: 8 };
    let bad_h = check_in(&v, &it(Kind::Haul, FAR_A, "0 0 0", 1));
    let bad_c = check_in(&v, &it(Kind::Configure, FAR_A, "bad:x", 1));
    assert!(matches!(bad_h, Err(Reject::Invalid(_))));
    assert!(matches!(bad_c, Err(Reject::Invalid(_))));

    // Upgrade 与 Configure 不动库存，reads/writes 均锁定 FACTORY_ID 修订。
    let up = check_in(&v, &it(Kind::Upgrade, FAR_A, "furnace_t2", 7)).unwrap();
    assert!(up.plan.op.n == 1 && up.ledger.0.is_empty() && up.reads == up.writes);
    assert!(up.reads[0].scope == Scope::whole(FACTORY_ID) && up.reads[0].rev == 12);
    let hold = launch_item(LaunchOrder::Hold);
    let cfg = check_in(&v, &it(Kind::Configure, FAR_A, hold, 3)).unwrap();
    assert!(cfg.plan.op.n == 1 && cfg.ledger.0.is_empty());
    let wd = check_in(&v, &it(Kind::Withdraw, FAR_A, "ore", 5)).unwrap();
    assert!(wd.ledger.0[0].1 == Place::Machine(FAR_A) && wd.ledger.0[0].2 == -5);

    let mut stage = FactoryStage::default();
    for p in [&up.plan, &cfg.plan, &wd.plan] {
        apply_in(&v, &mut stage, p).unwrap();
    }
    assert!(stage.ops().len() == 3 && stage.staged(Kind::Withdraw, FAR_A, "ore") == 5);
}

#[test]
fn spec_helpers_round_trip_and_reject_invalid_payloads() {
    let want = CoverWant::PushRule {
        pull: true,
        tier: 2,
        rule: "tag:base:ingot&tier>=2",
    };
    let spec = CoverSpec {
        face: 3,
        want: Some(want.clone()),
    };
    assert_eq!(parse_cover(&cover_item(3, Some(&want))), Some(spec));
    assert_eq!(cover_item_key(&want), "cover_push_t2");
    assert_eq!(
        parse_cover(&cover_item(5, None)),
        Some(CoverSpec {
            face: 5,
            want: None
        })
    );
    assert!(parse_cover("cover:0:pump_at:push:1:0").is_none());
    assert!(parse_cover("cover:0:pump_at:push:1:2:extra").is_none());

    let cnt = InlineWant::Count("base:steel_plate", 6);
    let sh = InlineWant::Share(vec![1, 4, 8]);
    assert!(parse_inline(&inline_item(&cnt)) == Some(cnt));
    assert!(parse_inline(&inline_item(&sh)) == Some(sh));
    assert!(parse_inline("inline:bogus:1").is_none());

    for k in [[0, 0, 0], [3, REGULATE_MAX, 5]] {
        assert_eq!(parse_regulate(&regulate_item(k)), Some(k));
    }
    assert!(parse_regulate("regulate:10,0,0").is_none());
    assert!(parse_regulate("regulate:1,2").is_none());
    assert_eq!(cs::parse(&cs::setting(0, Some("s"))), Some((0, Some("s"))));
    assert_eq!(cs::parse(&cs::setting(2, None)), Some((2, None)));
    assert!(cs::parse("compartment:0:s").is_none());
    assert!(parse_switch(&switch_item(true)) == Some(true) && parse_switch("rig:x").is_none());
    let m = RouteOp::Add(RouteAdd::Maintain("plate", 4));
    assert_eq!(parse_route("route:add:maintain:plate:4"), Some(m));

    let f = FH::read(None).unwrap();
    assert!((f.code, f.charge) == (0, fq::FULL));
    let tuned = FH {
        code: 42,
        charge: 9,
    };
    let raw = tuned.bytes();
    assert!(FH::read(Some(&raw)) == Some(tuned));
    let bads: [&[u8]; 4] = [&[2, 42, 0, 9], &[1, 0, 0, 9], &[1, 42, 0, 17], &raw[..3]];
    assert!(bads.into_iter().all(|b| FH::read(Some(b)).is_none()));
    assert!(FC::parse("freq:put:12:plate:3").is_some());
    assert!(FC::parse("freq:put:0:plate:3").is_none());
    assert!(FC::parse("freq:put:12:plate:0").is_none());
    assert!(FC::parse(&"a".repeat(65)).is_none());
}

#[test]
fn stage_and_route_codecs_reject_corrupt_truncated_and_illegal_bytes() {
    let v = SiteView { rev: 5, room: 10 };
    let mut stage = FactoryStage::default();
    let batch = [
        it(Kind::Insert, FAR_A, "iron_ore", 2),
        it(Kind::Fuel, FAR_A, "coal", 1),
        it(Kind::Withdraw, FAR_B, "iron_ore", 3),
        it(Kind::Take, NEAR, "iron_ingot", 4),
        it(Kind::Choose, NEAR, "recipe:11", 1),
        it(Kind::Use, NEAR, "ignored", 1),
        it(Kind::Upgrade, FAR_B, "smelter_t2", 1),
        it(Kind::Configure, FAR_A, regulate_item([2, 4, 6]), 1),
    ];
    batch.iter().for_each(|x| apply(&v, &mut stage, x));
    let bytes = stage.encode();
    assert_eq!(FactoryStage::decode(&bytes).unwrap(), stage);
    for n in 0..bytes.len() {
        assert!(FactoryStage::decode(&bytes[..n]).is_err(), "len={n}");
    }
    assert!(FactoryStage::decode(&[bytes.as_slice(), &[0]].concat()).is_err());
    let (mut bv, mut bk, mut bc) = (bytes.clone(), bytes.clone(), bytes);
    bv[0] = 2;
    bk[5] = 99;
    bc[1..5].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!([&bv, &bk, &bc]
        .iter()
        .all(|b| FactoryStage::decode(b).is_err()));

    let mut bad_utf8 = vec![1u8, 1, 0, 0, 0, Kind::Insert.code()];
    mw_runtime::put3(&mut bad_utf8, NEAR);
    bad_utf8.extend([2, 0, 0xff, 0xfe, 1, 0, 0, 0]);
    assert!(FactoryStage::decode(&bad_utf8).is_err());

    let cfg = ["route:kits:1", "route:add:sweep", "route:order:iron:5"].map(String::from);
    let want = vec!["route:clear", "route:kits:1", "route:add:sweep"];
    assert_eq!(decode_program(&encode_program(&cfg)).unwrap(), want);
    assert!(decode_program(b"mw-route-program 9").is_none());
    assert!(decode_program(b"mw-route-program 1\nroute:order:iron:1").is_none());
    let many = format!(
        "{PROGRAM_MAGIC}{}",
        "\nroute:add:sweep".repeat(PROGRAM_LINES_MAX + 1)
    );
    let long = format!("{PROGRAM_MAGIC}\n{}", "x".repeat(PROGRAM_BYTES_MAX));
    assert!(decode_program(many.as_bytes()).is_none() && decode_program(long.as_bytes()).is_none());
}

#[test]
fn step_size_independence_produces_identical_stage_bytes() {
    let v = SiteView { rev: 9, room: 12 };
    let seq = [
        it(Kind::Insert, FAR_A, "ore", 3),
        it(Kind::Insert, FAR_A, "ore", 4),
        it(Kind::Fuel, FAR_A, "coal", 2),
        it(Kind::Configure, FAR_A, cs::setting(1, Some("water")), 1),
        it(Kind::Insert, FAR_B, "ore", 5),
        it(Kind::Take, NEAR, "ingot", 3),
    ];
    let run = |step: usize| {
        let mut s = FactoryStage::default();
        for ch in seq.chunks(step) {
            let ps: Vec<_> = ch.iter().map(|i| check_in(&v, i).unwrap().plan).collect();
            ps.iter().for_each(|p| apply_in(&v, &mut s, p).unwrap());
        }
        s
    };
    let (s1, s2, s3) = (run(1), run(2), run(3));
    assert!(s1 == s2 && s1 == s3 && s1.encode() == s2.encode() && s1.encode() == s3.encode());
    assert!(
        s1.staged(Kind::Insert, FAR_A, "ore") == 7 && s1.staged(Kind::Insert, FAR_B, "ore") == 5
    );
}

#[test]
fn far_64bit_coordinates_stay_isolated_across_stage_haul_bind_and_hand() {
    let v = SiteView { rev: 1, room: 6 };
    let mut s = FactoryStage::default();
    apply(&v, &mut s, &it(Kind::Insert, FAR_A, "alloy", 6));
    let extra = check_in(&v, &it(Kind::Insert, FAR_A, "alloy", 1)).unwrap();
    assert!(apply_in(&v, &mut s, &extra.plan).is_err());
    for pos in [FAR_B, NEAR, EXTREME] {
        apply(&v, &mut s, &it(Kind::Insert, pos, "alloy", 6));
        assert_eq!(s.staged(Kind::Insert, pos, "alloy"), 6);
    }
    assert_eq!(s.staged(Kind::Insert, FAR_A, "alloy"), 6);

    let haul = FactoryStage::haul(FAR_A, FAR_B);
    assert!(!haul.is_empty() && FactoryStage::decode(&haul.encode()).unwrap() == haul);
    let bind = encode_bind(FAR_A);
    assert!(decode_bind(&bind) == Some(FAR_A) && decode_bind(&bind[..bind.len() - 1]).is_none());

    let (x, z) = (FAR_A[0] as f64 + 0.5, FAR_A[2] as f64 + 0.5);
    let ok = remote_order(Some(FAR_A), FAR_A, [x + ZONE_RADIUS, 0.0, z], "alloy", 2);
    let oth = remote_order(Some(FAR_A), FAR_B, [x + ZONE_RADIUS, 0.0, z], "alloy", 2);
    let out = remote_order(
        Some(FAR_A),
        FAR_A,
        [x + ZONE_RADIUS + 2.0, 0.0, z],
        "alloy",
        2,
    );
    assert_eq!(ok.as_deref(), Ok("route:order:alloy:2"));
    assert_eq!(
        (oth, out),
        (Err(RemoteError::OtherDesk), Err(RemoteError::OutOfZone))
    );

    let (line, pos) = ("freq:open:9", fq::HAND);
    let fv = FV {
        player: 77,
        now: 12_345,
        pos,
        charge: 16,
        line,
    };
    let dec = FactoryStage::decode(&fv.stage().encode()).unwrap();
    let r = FV::logged(&dec.ops()[0].op).unwrap();
    assert_eq!(
        (r.pos, r.player, r.now, r.charge, r.line),
        (pos, 77, 12_345, 16, line)
    );
}
