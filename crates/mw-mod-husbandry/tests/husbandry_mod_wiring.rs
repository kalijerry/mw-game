//! 模组层牧群/个体/产率与宿主联动、编解码拒错、步长无关确定性与 64 位远坐标隔离测试。

use mw_items::{Catalog, ItemRegistry, ItemStack};
use mw_mod_husbandry::host::{
    AnimalStatus, AnimalUse, Cell, HusbandryHost, PastureHost, PenPos, Stray, TroughUse,
    ANIMAL_DAIRY_KIND as DAIRY, ANIMAL_FLEECE_KIND as FLEECE, BUCKET_ITEM, FODDER_ITEM,
    SHEARS_ITEM,
};
use mw_mod_husbandry::{bee_from_item, bee_item, herd_species, ApiarySite, SHEAR_YIELD};
use mw_runtime::local::Interval;
use mw_runtime::sites::power_link::Powered;
use mw_runtime::sites::supply_link::Piped;
use mw_runtime::sites::world_link::{ClimateAware, Stocked, WorldRequests};
use mw_runtime::sites::Site;
use mw_runtime::{coord, Coord};
use mw_world::sim_range::SimRange;
use mw_world::{BlockPos, ChunkPos, WorldEvent};
use std::collections::BTreeSet;

#[derive(Default)]
struct WorldStub {
    seed: u64,
    strays: Vec<Stray>,
    next_id: u64,
}
impl WorldStub {
    fn new(seed: u64) -> Self {
        Self {
            seed,
            next_id: 1_000,
            ..Default::default()
        }
    }
    fn add(&mut self, id: u64, sp: &str, pos_mm: [Coord; 3]) {
        self.strays.push(Stray {
            id,
            species: sp.into(),
            pos_mm,
        });
    }
}
impl PastureHost for WorldStub {
    fn loaded(&self, _: PenPos) -> bool {
        true
    }
    fn seed(&self) -> u64 {
        self.seed
    }
    fn cell(&self, p: PenPos) -> Option<Cell> {
        Some(if p[1] == 4 { Cell::Grass } else { Cell::Open })
    }
    fn strays(&self) -> Vec<Stray> {
        self.strays.clone()
    }
    fn spawn(&mut self, sp: &str, p: [Coord; 3]) -> Option<u64> {
        self.next_id += 1;
        self.add(self.next_id, sp, p);
        Some(self.next_id)
    }
    fn drop_item(&mut self, _: PenPos, _: &str, _: u32) {}
    fn auto_collect(&self) -> bool {
        false
    }
}

fn items() -> ItemRegistry {
    let mut c = Catalog::default();
    let j = r#"{"items":[{"key":"bee_queen","name":"q","category":"material"},{"key":"bee_drone","name":"d","category":"material"},{"key":"stone","name":"s","category":"material"}]}"#;
    c.append(j, r#"{"recipes":[]}"#).unwrap();
    c.build().unwrap().0
}
fn step(h: &mut HusbandryHost, w: &mut WorldStub, from: u64, to: u64) {
    h.step(to, &[], Interval { from, to }, w);
}
fn mm(p: PenPos, dx: Coord) -> [Coord; 3] {
    [p[0] * 1_000 + dx, p[1] * 1_000, p[2] * 1_000 + 400]
}
fn ind_site() -> ApiarySite {
    let mut s = ApiarySite::place(&["industrial"]).unwrap();
    s.edit("store", &["apiary_module_sieve", "1"]).unwrap();
    s
}

#[test]
fn host_trough_mix_collector_and_livestock_wiring() {
    let mut w = WorldStub::new(7);
    let pos: PenPos = [coord(20), coord(64), coord(20)];
    w.add(1, DAIRY, mm(pos, 400));
    w.add(2, DAIRY, mm(pos, 800));
    w.add(3, FLEECE, [coord(50_000), coord(64_000), coord(50_000)]);
    let mut h = HusbandryHost::new();
    h.stock_feed(pos, 0);
    step(&mut h, &mut w, 0, 0);
    assert!(h.penned(1) && h.penned(2) && !h.penned(3) && h.hungry(pos));
    h.stock_mix(pos);
    assert!(!h.hungry(pos));
    step(&mut h, &mut w, 0, 30_000);
    let first = h.produced(pos)[0].0.clone();
    h.shipped(pos, &first);
    assert!(h.produced(pos).iter().all(|(k, _)| k != &first));
    let milk = h.interact_animal(1, DAIRY, BUCKET_ITEM, 30_000, &mut w);
    let cd = h.interact_animal(1, DAIRY, BUCKET_ITEM, 31_000, &mut w);
    let sh = h.interact_animal(3, FLEECE, SHEARS_ITEM, 30_000, &mut w);
    let lv = h.interact_animal(1, DAIRY, FODDER_ITEM, 30_000, &mut w);
    assert!(matches!(
        milk,
        AnimalUse::Milked {
            item: "milk",
            count: 1
        }
    ));
    assert!(matches!(cd, AnimalUse::Cooldown { .. }));
    assert!(matches!(
        sh,
        AnimalUse::Sheared {
            item: "fleece",
            count: SHEAR_YIELD
        }
    ));
    assert_eq!(lv, AnimalUse::FedLove);
    let AnimalUse::Bred { baby_id } = h.interact_animal(2, DAIRY, FODDER_ITEM, 30_000, &mut w)
    else {
        panic!("expected Bred")
    };
    assert!(h
        .animal_status(baby_id, 30_000)
        .juvenile_remaining_ms
        .is_some());
    let juv = h.interact_animal(baby_id, DAIRY, FODDER_ITEM, 30_000, &mut w);
    assert!(matches!(juv, AnimalUse::FedJuvenile { matured: false, .. }));
    h.on_actor_removed(baby_id);
    assert_eq!(h.animal_status(baby_id, 30_000), AnimalStatus::default());
    assert!(h.break_trough(pos).is_empty());
    assert_eq!(h.use_idle(pos, 35_000), TroughUse::Idle);
}

#[test]
fn apiary_site_host_links_power_pipe_store_and_unload() {
    let mut s = ApiarySite::place(&["industrial"]).unwrap();
    let v = s.view();
    assert_eq!(
        (
            v.accepts("apiary_module_sieve"),
            v.accepts("apiary_module_yield")
        ),
        (1, 3)
    );
    assert_eq!((v.accepts("hive_frame_life"), v.demand_per_s()), (0, 0));
    assert!(v.thirst().is_none());
    s.edit("store", &["apiary_module_sieve", "1"]).unwrap();
    s.edit("store", &["mutagen", "2"]).unwrap();
    assert!(s.edit("store", &["hive_frame_life", "1"]).is_err());
    s.edit("climate", &["3", "1"]).unwrap();
    assert_eq!(s.view().climate_seen(), (3, 1));
    s.edit("apiary", &["queen", "field", "field"]).unwrap();
    assert!(s.view().demand_per_s() > 0 && !s.view().powered());
    s.edit("power", &["1"]).unwrap();
    s.advance(0, 0, 11);
    assert!(s.view().powered() && !s.view().world_requests().is_empty());
    assert_eq!(s.view().thirst(), Some(("ethanol", 3_000)));
    assert!(s.edit("pour", &["water", "500"]).is_err());
    assert!(s.edit("pour", &["ethanol", "oops"]).is_err());
    s.edit("pour", &["ethanol", "2500"]).unwrap();
    assert!(s.view().thirst().is_none());
    s.advance(0, 100_000, 11);
    assert!(s
        .view()
        .stock()
        .iter()
        .any(|(k, n)| k == "pollen_cluster" && *n == 3));
    s.edit("unload", &["pollen_cluster", "3"]).unwrap();
    assert!(s.view().stock().iter().all(|(k, _)| k != "pollen_cluster"));
    let reg = items();
    assert!(bee_from_item(&reg, ItemStack::new(reg.id("stone").unwrap(), 1)).is_err());
    assert!(bee_item(&reg, true, &[0x01]).is_err());
}

#[test]
fn state_codec_roundtrip_and_corrupt_payload_rejection() {
    let mut w = WorldStub::new(7);
    let pos: PenPos = [coord(4), coord(64), coord(-4)];
    let (hx, hz) = (0..200)
        .flat_map(|x| (0..200).map(move |z| (coord(x), coord(z))))
        .find(|&(x, z)| herd_species(7, x, z).is_some())
        .unwrap();
    let mut h = HusbandryHost::new();
    h.stock_mix(pos);
    h.register_juvenile(55, DAIRY, 1_000);
    let ev = [WorldEvent::ChunkLoaded(ChunkPos::new(hx, 0, hz))];
    h.step(1_000, &ev, Interval { from: 0, to: 1_000 }, &mut w);
    let saved = h.save();
    let mut ld = HusbandryHost::new();
    ld.load(Some(&saved), None).unwrap();
    assert_eq!(
        (ld.save(), ld.animal_status(55, 1_000)),
        (saved.clone(), h.animal_status(55, 1_000))
    );
    let (mut bad_v, mut tail) = (saved.clone(), saved.clone());
    bad_v[0] = 99;
    tail.push(0xaa);
    for b in [&[][..], &saved[..saved.len() / 2], &bad_v, &tail] {
        assert!(HusbandryHost::new().load(Some(b), None).is_err());
    }
    let mut s = ind_site();
    s.edit("pour", &["ethanol", "1000"]).unwrap();
    s.advance(0, 20_000, 3);
    let enc = s.encode();
    assert_eq!(ApiarySite::decode(&enc).unwrap().encode(), enc);
    let (mut bad_f, mut stail) = (enc.clone(), enc.clone());
    bad_f[0] = 2;
    stail.push(0xff);
    for b in [&enc[..5], &enc[..enc.len() - 4], &bad_f, &stail] {
        assert!(ApiarySite::decode(b).is_err());
    }
}

#[test]
fn step_size_independent_determinism() {
    let run_h = |steps: &[u64]| {
        let mut w = WorldStub::new(13);
        let pos: PenPos = [coord(10), coord(64), coord(10)];
        w.add(1, DAIRY, mm(pos, 400));
        w.add(2, DAIRY, mm(pos, 800));
        let mut h = HusbandryHost::new();
        h.stock_mix(pos);
        step(&mut h, &mut w, 0, 0);
        let mut at = 0;
        for &to in steps {
            step(&mut h, &mut w, at, to);
            at = to;
        }
        (h.save(), h.produced(pos), h.animal_status(1, at))
    };
    let jump = run_h(&[120_000]);
    let fixed: Vec<u64> = (1..=16).map(|i| i * 7_500).collect();
    let irr = [1_250, 9_000, 21_500, 40_000, 77_777, 120_000];
    assert!(jump == run_h(&fixed) && jump == run_h(&irr));
    let run_s = |steps: &[u64]| {
        let mut s = ind_site();
        for (op, a) in [
            ("climate", &["2", "1"][..]),
            ("pour", &["ethanol", "1500"]),
            ("apiary", &["queen", "field", "field"]),
            ("power", &["1"]),
        ] {
            s.edit(op, a).unwrap();
        }
        let mut at = 0;
        for &to in steps {
            s.advance(at, to, 19);
            at = to;
        }
        (s.encode(), s.view())
    };
    let s_irr = [500, 19_999, 20_000, 61_234, 100_000];
    assert_eq!(run_s(&[100_000]), run_s(&s_irr));
}

#[test]
fn far_64bit_coord_isolation_and_sim_range() {
    let shift: Coord = coord(1) << if size_of::<Coord>() > 4 { 40 } else { 17 };
    let origin: PenPos = [coord(0), coord(64), coord(0)];
    let far_pos: PenPos = [shift, coord(64), shift];
    let far_neg: PenPos = [-shift, coord(64), -shift];
    let mut w = WorldStub::new(23);
    for (id, p) in [(10, origin), (20, far_pos), (30, far_neg)] {
        w.add(id, DAIRY, mm(p, 400));
    }
    let mut h = HusbandryHost::new();
    for p in [origin, far_pos, far_neg] {
        h.stock_feed(p, 0);
    }
    h.stock_mix(far_pos);
    let center = BlockPos::new(far_pos[0], far_pos[1], far_pos[2]).chunk();
    let range = SimRange::new(vec![center], 1, BTreeSet::new());
    let z = Interval { from: 0, to: 0 };
    let t = Interval {
        from: 0,
        to: 30_000,
    };
    h.step_in(0, &[], z, &mut w, Some(&range));
    h.step_in(30_000, &[], t, &mut w, Some(&range));
    assert!(h.penned(20) && !h.produced(far_pos).is_empty());
    assert!(h.produced(origin).is_empty() && h.produced(far_neg).is_empty());
    let mut re = HusbandryHost::new();
    re.load(Some(&h.save()), None).unwrap();
    assert!(re.pasture().pen(far_pos).is_some() && re.pasture().pen(far_neg).is_some());
    let _ = re.break_trough(far_pos);
    let p = re.pasture();
    assert!(p.pen(far_pos).is_none() && p.pen(far_neg).is_some() && p.pen(origin).is_some());
}
