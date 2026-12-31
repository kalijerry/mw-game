//! `mw-actions` 编排接线测试：合并守卫、触达视线、连锁/矿脉选格、远坐标吸取守恒与工厂面件/同频拒收。
mod basekit;

use basekit::{terrain::STONE, *};
use mw_actions::chain::{extra_wear, select, select_vein, ChainRules};
use mw_actions::factory::{
    check_frequency_chest, is_cover_spec, is_disk_program, run_factory, without_terrain,
    FactoryRequest, FactoryViews,
};
use mw_actions::reach::{block_reach, check_aim_within, check_pickup, check_reach, Sight};
use mw_actions::vacuum::{commit_vacuum, run_vacuum, VacuumRequest};
use mw_actions::{merge_allowed, Lookup, Part};
use mw_mod_factory::{frequency::HAND as FREQ_HAND, FactoryOp, FactoryRead, Kind};
use mw_runtime::action::{Ledger, Pin, Place, Reason, Reject, ResKey, Scope};
use mw_world::{state::Aabb, Coord};

const FAR_X: Coord = 1_000_000_000_000;
const FAR_Z: Coord = -FAR_X;
const FAR_CHEST: [Coord; 3] = [FAR_X, 65, FAR_Z];

#[derive(Default)]
struct FakeLookup {
    revs: std::collections::BTreeMap<Scope, u64>,
    stock: std::collections::BTreeMap<(Place, ResKey), i64>,
    room: std::collections::BTreeMap<(Place, ResKey), i64>,
}

impl Lookup for FakeLookup {
    fn revision(&self, scope: &Scope) -> Option<u64> {
        self.revs.get(scope).copied()
    }
    fn stock(&self, place: &Place, key: &ResKey) -> Option<i64> {
        self.stock.get(&(*place, key.clone())).copied()
    }
    fn room(&self, place: &Place, key: &ResKey) -> Option<i64> {
        self.room.get(&(*place, key.clone())).copied()
    }
}

struct NoopFactory;
impl FactoryRead for NoopFactory {
    fn rev(&self) -> u64 {
        1
    }
    fn room(&self, _: Kind, _: [Coord; 3], _: &str) -> Option<u32> {
        None
    }
}

fn pn(scope: Scope, rev: u64) -> Pin {
    Pin { scope, rev }
}
fn rw(domain: &'static str, p: Pin, ledger: Ledger) -> Part {
    Part {
        domain,
        reads: vec![p],
        writes: vec![p],
        ledger,
    }
}
fn xfer(key: &ResKey, from: Place, to: Place, qty: i64) -> (Ledger, Ledger) {
    let (mut a, mut b) = (Ledger::default(), Ledger::default());
    a.push(key.clone(), from, -qty);
    b.push(key.clone(), to, qty);
    (a, b)
}

#[test]
fn merge_guards_and_deterministic_ordering() {
    let (sa, sb) = (Scope::whole("alpha"), Scope::whole("beta"));
    let (pa, pb) = (pn(sa, 2), pn(sb, 5));
    let key = ResKey::plain("iron_ingot");
    let (src, dst) = (Place::Inventory(1), Place::Container(FAR_CHEST));
    let mut now = FakeLookup::default();
    now.revs.extend([(sa, 2), (sb, 5)]);
    now.stock.insert((src, key.clone()), 3);
    now.room.insert((dst, key.clone()), 4);
    let e = Ledger::default;
    // 跨域写冲突、未知作用域、预期修订过期。
    let clash = vec![rw("alpha", pa, e()), rw("beta", pa, e())];
    assert_eq!(merge_allowed(&[], clash, &[], &now), Err(Reject::Conflict));
    let miss = vec![rw("gamma", pn(Scope::whole("gamma"), 1), e())];
    assert_eq!(merge_allowed(&[], miss, &[], &now), Err(Reject::Missing));
    let stale = Err(Reject::Stale {
        scope: sb,
        expected: 4,
        actual: 5,
    });
    assert_eq!(
        merge_allowed(&[], vec![rw("alpha", pa, e())], &[pn(sb, 4)], &now),
        stale
    );
    // 扣减超过现有量；放入超过容量报出缺口 short。
    let (la, lb) = xfer(&key, src, dst, 4);
    let over = vec![rw("alpha", pa, la), rw("beta", pb, lb)];
    assert!(matches!(
        merge_allowed(&[], over, &[], &now),
        Err(Reject::Invalid(_))
    ));
    now.stock.insert((src, key.clone()), 10);
    let (la, lb) = xfer(&key, src, dst, 6);
    let full = vec![rw("alpha", pa, la), rw("beta", pb, lb)];
    let no_sp = Err(Reject::NoSpace {
        key: key.clone(),
        short: 2,
    });
    assert_eq!(merge_allowed(&[], full, &[], &now), no_sp);
    // Burn 行跳过 stock/room 检查；交换输入顺序后 pins 与 touched 一致且升序去重。
    let (mut burn, _) = xfer(&key, src, Place::Burn(Reason::Consume), 2);
    burn.push(key.clone(), Place::Burn(Reason::Consume), 2);
    let part = Part {
        domain: "alpha",
        reads: vec![pb, pa],
        writes: vec![pa],
        ledger: burn,
    };
    let ok = merge_allowed(&[Reason::Consume], vec![part], &[], &now).unwrap();
    assert_eq!((ok.touched, ok.pins), (vec![sa], vec![pa, pb]));
    let (la, lb) = xfer(&key, src, dst, 3);
    let (a, b) = (rw("alpha", pa, la), rw("beta", pb, lb));
    let fwd = merge_allowed(&[], vec![a.clone(), b.clone()], &[], &now).unwrap();
    let rev = merge_allowed(&[], vec![b, a], &[], &now).unwrap();
    assert_eq!((fwd.pins, fwd.touched), (rev.pins, rev.touched));
}

#[test]
fn reach_and_aim_hold_at_far_64bit_coord() {
    let eye = [FAR_X as f64 - 3.5, 65.5, FAR_Z as f64 + 0.5];
    let far_eye = [FAR_X as f64 - 5.5, 65.5, FAR_Z as f64 + 0.5];
    let reach = block_reach();
    assert_eq!(check_reach(eye, FAR_CHEST, reach), Ok(()));
    assert_eq!(
        check_reach(far_eye, FAR_CHEST, reach),
        Err(Reject::OutOfReach)
    );
    let clear = |c: [Coord; 3]| {
        if c == FAR_CHEST {
            vec![Aabb::FULL]
        } else {
            vec![]
        }
    };
    assert_eq!(
        check_aim_within(reach, eye, FAR_CHEST, Sight::Block, &clear),
        Ok(())
    );
    let blocked = |c: [Coord; 3]| {
        if c == FAR_CHEST || c == [FAR_X - 1, 65, FAR_Z] {
            vec![Aabb::FULL]
        } else {
            vec![]
        }
    };
    let nos = Err(Reject::NoLineOfSight);
    assert_eq!(
        check_aim_within(reach, eye, FAR_CHEST, Sight::Block, &blocked),
        nos
    );
    let b = [FAR_X as f64, 65.0, FAR_Z as f64];
    assert_eq!(check_pickup(b, [b[0] + 2.4, 65.0, b[2]]), Ok(()));
    assert_eq!(
        check_pickup(b, [b[0] + 2.6, 65.0, b[2]]),
        Err(Reject::OutOfReach)
    );
}

#[test]
fn chain_select_handles_coord_max_and_vein_filters() {
    assert!(!ChainRules::switched(false).enabled && ChainRules::switched(true).enabled);
    assert_eq!(
        (extra_wear(None), extra_wear(Some("base:pick_stone"))),
        (0, 0)
    );
    let corner: [Coord; 3] = [Coord::MAX, 64, Coord::MIN];
    let take = |c: [Coord; 3]| c[0] >= Coord::MAX - 1 && c[1] == 64 && c[2] == Coord::MIN;
    assert_eq!(
        select(corner, 4, take),
        vec![[Coord::MAX - 1, 64, Coord::MIN]]
    );
    let iron = |_| Some(("base:ore_iron", 1));
    assert!(select_vein(FAR_CHEST, (0, 10), (2, 100), iron, |_| true).is_empty());
    assert!(select_vein(FAR_CHEST, (10, 0), (2, 100), iron, |_| true).is_empty());
    let (prot, ctrl) = ([FAR_X + 1, 65, FAR_Z], [FAR_X, 66, FAR_Z]);
    let vein = |c: [Coord; 3]| {
        if c == ctrl {
            Some(("base:ore_complex_controller_t2", 1))
        } else if c[1] == 65 && c[2] == FAR_Z && (FAR_X..=FAR_X + 2).contains(&c[0]) {
            Some(("base:ore_iron", 1))
        } else {
            None
        }
    };
    let a = select_vein(FAR_CHEST, (8, 8), (2, 100), vein, |c| c != prot);
    assert_eq!(
        a,
        select_vein(FAR_CHEST, (8, 8), (2, 100), vein, |c| c != prot)
    );
    assert!(!a.contains(&prot) && !a.contains(&ctrl));
}

#[test]
fn vacuum_far_coord_conserves_items_and_partial_fit() {
    let mut w = World::new();
    let mut stacks = vec![("stone", 60)];
    stacks.resize(27, ("dirt", 64));
    w.put_chest(FAR_CHEST, &stacks);
    let id = w.put_drop([FAR_X as f64 + 6.9, 65.5, FAR_Z as f64 + 0.5], "stone", 10);
    let r = VacuumRequest {
        chest: FAR_CHEST,
        drop_id: id,
        pulse: 1,
        now_ms: 1000,
        range: 6,
        allow: None,
        expect: vec![],
    };
    let out = run_vacuum(&w.views(), &r).unwrap();
    let key = ResKey::plain("stone");
    let rows = &out.ledger.0;
    assert!(rows.contains(&(key.clone(), Place::Ground(id), -4)));
    assert!(rows.contains(&(key, Place::Container(FAR_CHEST), 4)));
    commit_vacuum(out.stages, &mut w.drops, &mut w.chests, r.now_ms);
    let ground = i64::from(mw_mod_drops::DropsRead::get(&w.drops, id).unwrap().count);
    let mut chest = 0i64;
    for (k, n) in w
        .chests
        .get(FAR_CHEST)
        .unwrap()
        .keyed()
        .into_iter()
        .flatten()
    {
        if k.item == "stone" {
            chest += i64::from(n);
        }
    }
    assert_eq!((chest, ground, chest + ground), (64, 6, 70));
}

#[test]
fn factory_cover_and_frequency_reject_paths() {
    assert!(is_cover_spec("cover:0:readout") && is_cover_spec("base:cover:0:readout"));
    assert!(!is_cover_spec("freq:open:1") && !is_disk_program("cover:0:readout"));
    assert!(without_terrain(Kind::Configure, FREQ_HAND, "freq:open:1"));
    assert!(!without_terrain(Kind::Configure, FAR_CHEST, "freq:open:1"));
    let clear = |c: [Coord; 3]| (c == FAR_CHEST).then_some(Aabb::FULL).into_iter().collect();
    let near_f = [FAR_X as f64 - 2.5, 64.0, FAR_Z as f64 + 0.5];
    let far_f = [FAR_X as f64 - 9.0, 64.0, FAR_Z as f64 + 0.5];
    assert_eq!(check_frequency_chest(near_f, FAR_CHEST, &clear), Ok(()));
    assert_eq!(
        check_frequency_chest(far_f, FAR_CHEST, &clear),
        Err(Reject::OutOfReach)
    );
    let mut w = World::new();
    w.join(ME, &[("stone", 1)]);
    w.put_block(AHEAD, STONE);
    let before = w.digest();
    let base = w.request(ME, mw_actions::Action::Pickup { drop_id: 0 });
    let run = |pos: [Coord; 3], item: &str, n: u32| {
        let action = FactoryOp {
            kind: Kind::Configure,
            pos,
            item: item.into(),
            n,
        };
        let r = FactoryRequest {
            player: ME,
            op: base.op,
            now_ms: base.now_ms,
            seq: base.seq,
            action,
            expect: vec![],
        };
        run_factory(
            &FactoryViews {
                base: w.views(),
                factory: &NoopFactory,
                seat: None,
            },
            &r,
        )
    };
    assert!(matches!(
        run(FREQ_HAND, "freq:bad", 1),
        Err(Reject::Invalid(_))
    ));
    assert!(matches!(
        run(FREQ_HAND, "freq:open:12", 2),
        Err(Reject::Invalid(_))
    ));
    assert!(matches!(
        run(AHEAD, "freq:open:12", 1),
        Err(Reject::Invalid(_))
    ));
    assert_eq!(
        run(FREQ_HAND, "freq:open:12", 1).unwrap_err(),
        Reject::Missing
    );
    assert_eq!(w.digest(), before);
}
