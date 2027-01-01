//! 精粹谱、推导、坩埚、熔炉、力场、燃烧桥接与注魔跨模块接线集成测试。

use mw_magic::magic_essence_network_storage::{Amounts, Cell, CellTier, Kind, Network};
use mw_magic::magic_essence_network_storage_later::{PortableTerminal, TERMINAL_RANGE};
use mw_magic::*;
use mw_power::{Port, PowerClient};
use std::collections::BTreeMap;

use Essence::*;

fn sp(parts: &[(Essence, u32)]) -> Spectrum {
    Spectrum::new(parts)
}

fn port(seq: u32) -> Port {
    Port {
        node: 1,
        tier: 0,
        width: 1,
        seq,
    }
}

fn step_furnace(f: &mut Furnace, from: u64, to: u64) {
    let mut t = from;
    loop {
        let reqs = f.requests(t);
        let grant: Vec<u64> = reqs.iter().map(|r| r.demand).collect();
        f.step(t, &grant);
        match f.next_event_ms(t) {
            Some(next) if next <= to => t = next,
            _ => break,
        }
    }
    let final_grant: Vec<u64> = f.requests(to).iter().map(|r| r.demand).collect();
    f.step(to, &final_grant);
}

#[test]
fn essence_taxonomy_derive_to_arbitrage_check() {
    for (idx, e) in Essence::ALL.into_iter().enumerate() {
        assert_eq!(Essence::from_key(e.key()), Some(e));
        assert!(!e.name().is_empty());
        if idx < 4 {
            assert!(e.is_base());
            assert_eq!(e.parts(), None);
        } else {
            assert!(!e.is_base());
            let (a, b) = e.parts().expect("compound essence has two base parts");
            assert!(a.is_base() && b.is_base() && a != b);
        }
    }
    assert_eq!(Essence::from_key("unknown_essence"), None);

    let base: BTreeMap<String, Spectrum> = [
        ("ore_a", sp(&[(Rigid, 6), (Decay, 2)])),
        ("fuel_a", sp(&[(Heat, 8)])),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect();

    let r = |id, out: &str, n, ins: &[(&str, u32)], tag, production| DeriveRecipe {
        id,
        output: out.into(),
        out_count: n,
        inputs: ins.iter().map(|(k, q)| (k.to_string(), *q)).collect(),
        tag,
        production,
    };
    let recipes = vec![
        r(10, "bar_a", 1, &[("ore_a", 1), ("fuel_a", 1)], Cast, true),
        r(11, "gear_a", 2, &[("bar_a", 2)], Tough, true),
        r(99, "gear_a", 1, &[("bar_a", 9)], Ash, false),
    ];

    let derived = derive_spectra(&base, &recipes, &BTreeMap::new()).unwrap();
    let bar = derived["bar_a"];
    assert_eq!(bar, sp(&[(Rigid, 3), (Heat, 4), (Decay, 1), (Cast, 1)]));
    assert_eq!((bar.kinds(), bar.total(), bar.is_empty()), (4, 9, false));
    let keys: Vec<Essence> = bar.iter().map(|(e, _)| e).collect();
    assert_eq!(keys, vec![Rigid, Heat, Decay, Cast]);
    assert_eq!(derived["gear_a"], sp(&[(Rigid, 1), (Heat, 2), (Tough, 1)]));

    // 9 单位总量需 4500ms * 10 = 45_000mU；4 炽燃烧收益 16_000mU，严格亏损。
    assert!(check_no_arbitrage(&derived, ENERGY_PER_HEAT).is_ok());
    let bad = check_no_arbitrage(&derived, 20).unwrap_err();
    assert_eq!(bad.len(), 2);
    assert_eq!(
        (bad[0].item.as_str(), bad[0].spent, bad[0].gained),
        ("bar_a", 45_000, 80_000)
    );
    assert_eq!(
        (bad[1].item.as_str(), bad[1].spent, bad[1].gained),
        ("gear_a", 40_000, 40_000)
    );

    // 指定的配方编号不在候选生产配方中时返回 Ambiguous。
    let pick: BTreeMap<String, u32> = [("bar_a".into(), 999)].into();
    assert_eq!(
        derive_spectra(&base, &recipes, &pick),
        Err(DeriveError::Ambiguous {
            item: "bar_a".into(),
            recipes: vec![10],
        })
    );
}

#[test]
fn cauldron_half_yield_limits_and_rollback_on_rejection() {
    let mut held = Spectrum::default();
    assert!(held.is_empty());

    // 奇数 1 除以 2 向下取整为 0，不占用 4 种上限名额。
    let first = sp(&[(Rigid, 8), (Flow, 6), (Heat, 4), (Decay, 2), (Ash, 1)]);
    held = cauldron(&held, &first).unwrap();
    assert_eq!(held.kinds(), 4);
    assert_eq!(held, sp(&[(Rigid, 4), (Flow, 3), (Heat, 2), (Decay, 1)]));

    // 第 5 种非零精粹拒收且原状态不变。
    let fifth = sp(&[(Cast, 2)]);
    let before = held;
    assert_eq!(cauldron(&held, &fifth), Err(CauldronError::TooManyKinds));
    assert_eq!(held, before);

    // 恰好填满单槽上限 20 可通过；再加 1 则整批拒收且无部分扣取。
    let fill = sp(&[(Rigid, 32)]);
    held = cauldron(&held, &fill).unwrap();
    assert_eq!(held[Rigid], 20);
    let overflow = sp(&[(Rigid, 2), (Flow, 2)]);
    let snap = held;
    assert_eq!(cauldron(&held, &overflow), Err(CauldronError::Full));
    assert_eq!(held, snap);
}

#[test]
fn furnace_power_gating_and_output_protection_to_infusion() {
    let mut f = Furnace::new(port(0));
    let item = sp(&[(Rigid, 6), (Heat, 10)]);
    assert_eq!(dissolve_ms(&item), 8_000);
    f.order(item, 7);

    // 供电不足（低于 FURNACE_POWER）时不推进进度也不消耗能量。
    let req = f.requests(0);
    assert_eq!(req.len(), 1);
    assert_eq!(req[0].demand, FURNACE_POWER);
    f.step(0, &[FURNACE_POWER - 1]);
    f.step(10_000, &[FURNACE_POWER - 1]);
    assert_eq!((f.finished(), f.spent_milli()), (0, 0));

    // 足额供电跑完前 6 件（Heat 60/64），第 7 件因缺 6 格空间被挡在队列里。
    step_furnace(&mut f, 10_000, 10_000 + 8_000 * 7);
    assert_eq!(
        (f.finished(), f.tanks()[Rigid], f.tanks()[Heat]),
        (6, 36, 60)
    );
    assert_eq!(
        f.waiting(),
        Some(Waiting {
            essence: Heat,
            short: 6,
        })
    );

    // 取出一部分注入 Infusion，先缺项等待再补齐完成，余量保留在 supply 中。
    let mut supply = Spectrum::default();
    supply[Rigid] = f.take(70_000, Rigid, 12);
    supply[Heat] = f.take(70_000, Heat, 6);
    assert_eq!(f.waiting(), None);

    let mut inf = Infusion::new(sp(&[(Rigid, 18), (Heat, 10)]));
    assert!(!inf.pull(&mut supply));
    assert_eq!(supply, Spectrum::default());
    assert_eq!(inf.missing(), sp(&[(Rigid, 6), (Heat, 4)]));

    step_furnace(&mut f, 70_000, 78_000);
    assert_eq!(f.finished(), 7);
    supply[Rigid] = f.take(78_000, Rigid, 10);
    supply[Heat] = f.take(78_000, Heat, 10);
    assert!(inf.pull(&mut supply));
    assert!(inf.done());
    assert_eq!(inf.missing(), Spectrum::default());
    assert_eq!(supply, sp(&[(Rigid, 4), (Heat, 6)]));
}

#[test]
fn furnace_to_burner_energy_bridge_and_step_cut_invariance() {
    let mut f = Furnace::new(port(1));
    let fuel = sp(&[(Rigid, 2), (Heat, 7)]);
    f.order(fuel, 2);
    step_furnace(&mut f, 0, 10_000);
    let heat = u64::from(f.take(10_000, Heat, TANK_CAP));
    assert_eq!(heat, 14);

    let run = |step_ms: u64| {
        let mut b = Burner::with_heat(heat);
        assert_eq!(b.draw(0, 500), 0);
        let mut got = 0_u64;
        let mut elapsed = 0_u64;
        while elapsed < 10_000 {
            let dt = step_ms.min(10_000 - elapsed);
            // 请求超过上限以验证限速钳位。
            got += b.draw(Burner::max_output() + 50, dt);
            elapsed += dt;
        }
        (got, b.heat, b.available(1_000))
    };

    let coarse = run(10_000);
    let medium = run(250);
    let prime = run(13);
    assert_eq!(coarse, medium);
    assert_eq!(medium, prime);
    // 14 单位炽总能量 56_000mU，严格小于熔炉 2 件消耗 90_000mU。
    assert_eq!(coarse, (56_000, 0, 0));
    assert!(coarse.0 < f.spent_milli());
}

#[test]
fn field_zone_multi_tower_priority_cap_and_cut_determinism() {
    let run = |step_ms: u64| {
        let mut zone = Zone::new(20, 5);
        let mut towers = [Tower::new(12, 30), Tower::new(10, 40)];
        let mut elapsed = 0_u64;
        while elapsed < 10_000 {
            let dt = step_ms.min(10_000 - elapsed);
            zone.step(dt, &mut towers);
            elapsed += dt;
        }
        (zone, towers)
    };

    let fine = run(100);
    let prime = run(37);
    let coarse = run(10_000);
    assert_eq!(fine, prime);
    assert_eq!(prime, coarse);

    // 首秒 20+5=25：塔 0 拿 12，塔 1 拿 10，余 3；
    // 次秒 3+5=8：塔 0 优先拿走全部 8，之后每秒再生 5 全归塔 0，直到塔 0 满 30 后转给塔 1。
    let (zone, towers) = fine;
    assert_eq!(zone.cur, 0);
    assert_eq!(towers[0].tank, 30);
    assert_eq!(towers[1].tank, 40);

    // 无塔且存量已满时再生被 cap 截断。
    let mut full = Zone::new(50, 12);
    full.step(3_500, &mut []);
    assert_eq!(full.cur, 50);
}

#[test]
fn pedestal_stability_symmetry_and_far_coord_terminal_boundary() {
    let mut side: [Option<&str>; MAX_SIDE] = [None; MAX_SIDE];
    side[0] = Some("alpha");
    side[4] = Some("beta");
    side[2] = Some("gamma");
    side[6] = Some("gamma");
    // 1 对相同 (+10)，1 对不匹配同时扣 2 处 (-30)。
    let (st, mut cell) = (
        stability(&side, BASE_STABILITY - 20),
        Cell::new(CellTier::T1),
    );
    assert_eq!(
        (st.value, st.unpaired.as_slice(), st.ok(), st.deficit()),
        (BASE_STABILITY - 20, [1, 5].as_slice(), true, 0)
    );
    assert_eq!(cell.deposit(Kind::Ess(Rigid), 50), 50);
    let (mut net, term) = (Network::new(vec![cell]), PortableTerminal);
    let need = Amounts::from([(Kind::Ess(Rigid), 20)]);

    let origin: i64 = 1_000_000_000_000;
    let inside = PortableTerminal::in_range((origin + TERMINAL_RANGE) - origin, 0, 0);
    let outside = PortableTerminal::in_range((origin + TERMINAL_RANGE + 1) - origin, 0, 0);
    assert!(inside && !outside);
    assert!(PortableTerminal::in_range(36, 36, 36) && !PortableTerminal::in_range(37, 37, 37));
    assert_eq!(
        (
            term.stock(&net, Kind::Ess(Rigid), outside),
            term.preview(&net, &need, outside),
            term.order(&mut net, 1, &need, outside),
            net.available(Kind::Ess(Rigid)),
        ),
        (None, None, None, 50)
    );
    assert_eq!(
        (
            term.stock(&net, Kind::Ess(Rigid), inside),
            term.preview(&net, &need, inside),
            term.order(&mut net, 1, &need, inside),
            net.available(Kind::Ess(Rigid)),
        ),
        (Some(50), Some(Amounts::new()), Some(Ok(())), 30)
    );
}
