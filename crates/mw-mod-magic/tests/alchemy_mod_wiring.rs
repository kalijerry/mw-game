//! 炼金催化与魔力联动集成测试：蒸馏/熬釜/注谐与存储网络接线、守恒拒收、编解码及远坐标确定性。

use mw_magic::magic_essence_network_storage::Kind;
use mw_mod_magic::{
    kind_key, stability_of, BrewCauldron, BrewCauldronModule, BrewView, DistillModule, DistillView,
    EssenceStore, EssenceStoreModule, HerbDistillery, InfusionTable, InfusionTableModule, NetView,
    TableView, BREW_ID, DISTILL_HERB_CAP, DISTILL_ID, DISTILL_WATER_CAP_ML, STORE_ID, TABLE_ID,
    TABLE_TANK_T1, TABLE_TANK_T2,
};
use mw_runtime::sites::power_link::Powered;
use mw_runtime::sites::supply_link::{Needs, Piped};
use mw_runtime::sites::world_link::Stocked;
use mw_runtime::sites::{Site, SiteViews};
use mw_runtime::{BlockPos, Coord, MemoryStore, ModuleSet, RawCmd, World, WorldConfig};
use std::collections::BTreeMap;

const FAR_X: Coord = 10_000_000_000;
const FAR_Z: Coord = -9_000_000_000;
fn far(dx: Coord) -> BlockPos {
    BlockPos::new(FAR_X + dx, 64, FAR_Z)
}

fn world(threads: usize) -> World {
    let mut set = ModuleSet::new();
    set.add(EssenceStoreModule);
    set.add(DistillModule);
    set.add(BrewCauldronModule);
    set.add(InfusionTableModule);
    let (seed, opts) = (6376, WorldConfig::default());
    set.build(WorldConfig {
        threads,
        seed,
        ..opts
    })
    .unwrap()
}

fn u32_le(b: Vec<u8>) -> u32 {
    u32::from_le_bytes(b.try_into().unwrap())
}

fn qty(m: &BTreeMap<Kind, u32>, key: &str) -> u32 {
    m.iter()
        .filter(|(&k, _)| kind_key(k) == key)
        .map(|(_, &v)| v)
        .sum()
}

fn go<S: Site>(s: &mut S, cmd: &str) -> Result<Vec<u8>, String> {
    let mut it = cmd.split_whitespace();
    s.edit(it.next().unwrap(), &it.collect::<Vec<_>>())
}

fn ops<S: Site>(s: &mut S, cmds: &str) {
    for c in cmds.split(';') {
        go(s, c).unwrap();
    }
}

fn roundtrip<S: Site + PartialEq + std::fmt::Debug>(s: &S) -> Vec<u8> {
    let b = s.encode();
    assert_eq!(S::decode(&b).unwrap(), *s);
    assert!(S::decode(&b[..b.len() - 1]).is_err());
    b
}

struct Rig {
    w: World,
    p: [BlockPos; 6], // [term, port, tank, distill, brew, table]
    op: u64,
}

impl Rig {
    fn new(threads: usize) -> Self {
        let p = [0, 1, 1, 3, 4, 5].map(far);
        let mut r = Self {
            w: world(threads),
            p,
            op: 0,
        };
        r.p[2] = BlockPos::new(FAR_X + 1, 64, FAR_Z + 1);
        let [t, port, tank, d, b, tbl] = r.p;
        r.ok(STORE_ID, "place", t, "terminal 2");
        r.ok(STORE_ID, "place", port, "export");
        r.ok(STORE_ID, "place", tank, "tank");
        let lk = format!("{} {} {}", t.x, t.y, t.z);
        let tk = format!("tank {} {} {}", tank.x, tank.y, tank.z);
        r.ok(STORE_ID, "link", port, &lk);
        r.ok(STORE_ID, "set", port, &tk);
        r.ok(DISTILL_ID, "place", d, "");
        r.ok(BREW_ID, "place", b, "");
        r.ok(TABLE_ID, "place", tbl, "2");
        r
    }
    fn at(&mut self, tgt: &str, op: &str, p: BlockPos, a: &str) -> Result<Vec<u8>, String> {
        self.op += 1;
        let rev = self.w.revision(tgt).unwrap();
        let s = format!("{op} {} {} {} {a}", p.x, p.y, p.z);
        let payload = s.trim_end().as_bytes().to_vec();
        let c = RawCmd {
            target: tgt.into(),
            player: 1,
            op: self.op,
            expected_revision: rev,
            payload,
        };
        self.w
            .submit(c)
            .map(|r| r.output)
            .map_err(|e| format!("{e:?}"))
    }
    fn ok(&mut self, tgt: &str, op: &str, p: BlockPos, a: &str) -> Vec<u8> {
        self.at(tgt, op, p, a).unwrap()
    }
    fn sv<V: Clone + Send + Sync + 'static>(&self, p: BlockPos) -> V {
        (*self.w.snapshot::<SiteViews<V>>().unwrap().1[&p]).clone()
    }
    fn nv(&self) -> NetView {
        self.w.snapshot::<NetView>().unwrap().1.clone()
    }
}

#[test]
fn alchemy_pipeline_distill_brew_infuse_with_store_links() {
    let mut r = Rig::new(1);
    let [term, port, tank, dist, brew, tbl] = r.p;
    assert_eq!(u32_le(r.ok(STORE_ID, "insert", term, "tough 50")), 50);
    assert_eq!(u32_le(r.ok(STORE_ID, "insert", term, "flow 20")), 20);
    r.ok(STORE_ID, "order", term, "9 flow 10");
    r.ok(STORE_ID, "set", port, "target tough 40");
    assert_eq!(r.sv::<DistillView>(dist).thirst(), Some(("water", 1000)));
    r.ok(DISTILL_ID, "store", dist, "herb_bundle 4");
    r.ok(DISTILL_ID, "store", dist, "bucket_water 1");
    assert_eq!(r.sv::<DistillView>(dist).thirst(), None);
    for _ in 0..2 {
        r.ok(DISTILL_ID, "start", dist, "");
        r.ok(DISTILL_ID, "power", dist, "1");
        assert_eq!(r.sv::<DistillView>(dist).demand_per_s(), 8);
        r.w.advance(8000).unwrap();
        assert_eq!(r.sv::<DistillView>(dist).demand_per_s(), 0);
    }
    let want_d = vec![("herb_extract".into(), 2), ("bucket".into(), 1)];
    assert_eq!(r.sv::<DistillView>(dist).stock(), want_d);
    r.ok(DISTILL_ID, "unload", dist, "herb_extract 2");
    r.ok(BREW_ID, "store", brew, "brew_base_swift 1");
    r.ok(BREW_ID, "store", brew, "brew_mod_extend 1");
    r.ok(BREW_ID, "finish", brew, "");
    let want_b = vec![("potion_swift_long".into(), 1)];
    assert_eq!(r.sv::<BrewView>(brew).stock(), want_b);
    r.ok(BREW_ID, "store", brew, "brew_base_light 1");
    assert!(r.at(BREW_ID, "finish", brew, "").is_err());
    r.ok(BREW_ID, "unload", brew, "potion_swift_long 1");
    r.ok(BREW_ID, "finish", brew, "");
    for item in ["resonance_crystal 1", "herb_extract 1", "herb_extract 1"] {
        r.ok(TABLE_ID, "store", tbl, item);
    }
    r.ok(TABLE_ID, "infuse", tbl, "charm_nourish");
    for kind in ["flow", "tough"] {
        assert_eq!(r.sv::<TableView>(tbl).need(), Some((kind.into(), 8)));
        let w_cmd = format!("{kind} 8");
        assert_eq!(u32_le(r.ok(STORE_ID, "withdraw", term, &w_cmd)), 8);
        r.ok(TABLE_ID, "fill", tbl, &w_cmd);
        r.w.advance(1000).unwrap();
    }
    let tv: TableView = r.sv(tbl);
    assert_eq!(
        (tv.stock(), tv.tank),
        (vec![("charm_nourish".into(), 1)], None)
    );
    let net = r.nv();
    let tough = qty(&net.terminals[&term].stock, "tough")
        + qty(&net.tanks[&tank].held, "tough")
        + qty(&net.ports[&port].buffer, "tough");
    let (flow, resv) = (
        qty(&net.terminals[&term].stock, "flow"),
        qty(&net.terminals[&term].reserved, "flow"),
    );
    assert_eq!((tough, flow, resv), (42, 12, 10));
}

#[test]
fn conservation_overflow_and_missing_input_rejection() {
    let mut d = HerbDistillery::place(&[]).unwrap();
    go(&mut d, &format!("herbs {}", DISTILL_HERB_CAP - 1)).unwrap();
    let d0 = d.clone();
    assert!(go(&mut d, "store herb_bundle 2").is_err() && d == d0);
    go(
        &mut d,
        &format!("pour water {}", DISTILL_WATER_CAP_ML - 500),
    )
    .unwrap();
    assert!(go(&mut d, "store bucket_water 1").is_err());
    assert_eq!(d.view().accepts("bucket_water"), 0);
    assert!(go(&mut d, "unload herb_extract 1").is_err());
    go(&mut d, "start").unwrap();
    let (h, wa) = (DISTILL_HERB_CAP - 3, DISTILL_WATER_CAP_ML - 600);
    let want = format!("stock:herbs={h},water={wa},extract=0,bucket=0");
    assert_eq!(d.dismantle(None).unwrap(), want.into_bytes());

    let mut c = BrewCauldron::place(&[]).unwrap();
    assert!(go(&mut c, "store unknown_item 1").is_err());
    assert!(go(&mut c, "store brew_base_swift 2").is_err());
    go(&mut c, "store brew_base_swift 1").unwrap();
    let c0 = c.clone();
    assert!(go(&mut c, "store brew_mod_extend 5").is_err() && c == c0);
    ops(&mut c, "finish;store brew_base_swift 1;finish");
    assert_eq!(c.view().ready, Some(("base:potion_swift", 2)));
    assert!(go(&mut c, "unload potion_swift 3").is_err());

    let mut t1 = InfusionTable::place(&["1"]).unwrap();
    assert_eq!(u32_le(go(&mut t1, "fill heat 999").unwrap()), TABLE_TANK_T1);
    assert_eq!(u32_le(go(&mut t1, "fill flow 10").unwrap()), 0);
    let drained = format!("heat={TABLE_TANK_T1}");
    assert_eq!(go(&mut t1, "drain 999").unwrap(), drained.into_bytes());
    let mut t2 = InfusionTable::place(&["2"]).unwrap();
    let tank2 = u32_le(go(&mut t2, "fill tough 999").unwrap());
    assert_eq!(tank2, TABLE_TANK_T2);
    let bad = "ingot_steel resonance_crystal glass resonance_crystal glass";
    let bad_vec: Vec<String> = bad.split(' ').map(str::to_owned).collect();
    assert!(!stability_of(&bad_vec, 60).ok());
    for i in &bad_vec {
        go(&mut t2, &format!("store {i} 1")).unwrap();
    }
    let t0 = t2.clone();
    assert!(go(&mut t2, "infuse harmony_alloy_ingot").is_err() && t2 == t0);
    assert!(go(&mut t2, "unload harmony_alloy_ingot 1").is_err());
}

#[test]
fn codec_roundtrip_and_corrupt_payload_rejection() {
    let mut c = BrewCauldron::place(&[]).unwrap();
    ops(
        &mut c,
        "base forage;add concentrate;finish;base swift;add delay",
    );
    let (mut bad_ver, mut zero_n) = (roundtrip(&c), roundtrip(&c));
    bad_ver[0] = 9;
    let at = zero_n.len() - 4;
    zero_n[at..].copy_from_slice(&0u32.to_le_bytes());
    assert!(BrewCauldron::decode(&bad_ver).is_err());
    assert!(BrewCauldron::decode(&zero_n).is_err());
    let mut d = HerbDistillery::place(&[]).unwrap();
    ops(
        &mut d,
        "store herb_bundle 4;store bucket_water 1;start;power 1",
    );
    d.advance(0, 3200, 0);
    let (mut over_h, mut zero_left) = (roundtrip(&d), roundtrip(&d));
    over_h[1..5].copy_from_slice(&(DISTILL_HERB_CAP + 1).to_le_bytes());
    zero_left[18..26].copy_from_slice(&0u64.to_le_bytes());
    assert!(HerbDistillery::decode(&over_h).is_err());
    assert!(HerbDistillery::decode(&zero_left).is_err());
    let mut t = InfusionTable::place(&["2"]).unwrap();
    ops(&mut t, "fill rigid 30;start rigid 20");
    t.advance(0, 350, 0);
    let tb = roundtrip(&t);
    let (mut bad_tank, mut bad_bench) = (tb.clone(), tb[..tb.len() - 2].to_vec());
    bad_tank[10] = 200;
    bad_bench.extend(b";;unknown_recipe");
    assert!(InfusionTable::decode(&bad_tank).is_err());
    assert!(InfusionTable::decode(&bad_bench).is_err());
    let mut s = EssenceStore::place(&["2"]).unwrap();
    ops(&mut s, "insert heat 120;order 1 heat 40");
    roundtrip(&s);
}

#[test]
fn far_coord_64bit_determinism_across_step_splits_and_reload() {
    let run = |threads: usize, steps: &[u64], do_reload: bool| {
        let mut r = Rig::new(threads);
        let [term, port, _tank, dist, _brew, tbl] = r.p;
        r.ok(STORE_ID, "insert", term, "tough 80");
        r.ok(STORE_ID, "set", port, "target tough 50");
        r.ok(DISTILL_ID, "store", dist, "herb_bundle 2");
        r.ok(DISTILL_ID, "pour", dist, "water 100");
        r.ok(DISTILL_ID, "start", dist, "");
        r.ok(DISTILL_ID, "power", dist, "1");
        r.ok(TABLE_ID, "fill", tbl, "tough 40");
        r.ok(TABLE_ID, "start", tbl, "tough 30");
        for (i, &dt) in steps.iter().enumerate() {
            r.w.advance(dt).unwrap();
            if do_reload && i == 1 {
                let mut mem = MemoryStore::default();
                r.w.save(&mut mem).unwrap();
                let mut next = world(threads);
                next.load(&mut mem).unwrap();
                assert_eq!(r.w.digest(), next.digest());
                r.w = next;
            }
        }
        let (d, n) = (r.w.digest(), r.nv());
        (d, n, r.sv::<DistillView>(dist), r.sv::<TableView>(tbl))
    };
    assert_eq!(
        run(1, &[5000], false),
        run(4, &[250, 750, 1000, 1500, 1500], true)
    );
}
