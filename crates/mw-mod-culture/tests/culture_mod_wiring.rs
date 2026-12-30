//! 培养模组层部件/菌株链/里程碑预览联动、状态编解码容错、步长无关确定性与 64 位远坐标隔离测试。

use mw_genome::{Gene, Genome};
use mw_husbandry::{bee_genome_bytes, bee_schema};
use mw_mod_culture::{
    preview_cross, CultureModule, CultureSnapshot, CultureView, Part, Target, Want, CULTURE_ID,
    MANIFEST, PART_BLOCKS, PART_SCAN_MS, SUPPLY_BATCH, SUPPLY_ITEMS,
};
use mw_runtime::sites::{power_link::Powered, world_link::WorldRequest};
use mw_runtime::{BlockPos, Coord, ModuleSet, RawCmd, StateStore, StoreError, World, WorldConfig};
use std::collections::{BTreeMap, BTreeSet};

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

struct Lab {
    world: World,
    op: u64,
}
impl Lab {
    fn new(seed: u64) -> Self {
        let cfg = WorldConfig {
            seed,
            ..Default::default()
        };
        Self {
            world: ModuleSet::new().add(CultureModule).build(cfg).unwrap(),
            op: 0,
        }
    }
    fn submit(&mut self, payload: &str) -> bool {
        self.op += 1;
        let expected_revision = self.world.snapshot::<CultureSnapshot>().unwrap().0;
        let payload = payload.as_bytes().to_vec();
        self.world
            .submit(RawCmd {
                target: CULTURE_ID.into(),
                player: 1,
                op: self.op,
                expected_revision,
                payload,
            })
            .is_ok()
    }
    fn cmd(&mut self, payload: &str) {
        assert!(self.submit(payload), "{payload}");
    }
    fn batch(&mut self, c: &str, ops: &[&str]) {
        for item in ops {
            let (op, rest) = item.split_once(' ').unwrap_or((item, ""));
            self.cmd(format!("{op} {c} {rest}").trim_end());
        }
    }
    fn view(&self, p: BlockPos) -> &CultureView {
        &self.world.snapshot::<CultureSnapshot>().unwrap().1[&p]
    }
    fn attach(&mut self, p: BlockPos, blocks: &[&str]) {
        let reqs = self.view(p).requests.clone();
        let [WorldRequest::Read { id, offsets }] = &reqs[..] else {
            panic!("站点 {p:?} 邻格读取异常：{reqs:?}");
        };
        let mut names = blocks.to_vec();
        names.resize(offsets.len(), "other");
        self.cmd(&format!("world {} {id} {}", xyz(p), names.join(" ")));
    }
    fn setup(&mut self, p: BlockPos, strain: &str) {
        let c = xyz(p);
        self.cmd(&format!("place {c}"));
        self.attach(p, &PART_BLOCKS);
        let ino = format!("inoculate {strain}");
        let stock = [
            "stock sawdust 8",
            "stock fruit_puree 16",
            "stock fluid_extract 8",
        ];
        self.batch(
            &c,
            &[&ino, stock[0], stock[1], stock[2], "power 1", "temp 3"],
        );
    }
}
fn xyz(p: BlockPos) -> String {
    format!("{} {} {}", p.x, p.y, p.z)
}
fn bee(species: &str, wa: &str, wb: &str) -> Genome {
    let s = bee_schema();
    let mut genes = vec![Gene::pure(0); s.loci.len()];
    let (sp, wk) = (s.locus("species").unwrap(), s.locus("work").unwrap());
    genes[sp] = Gene::pure(s.allele(sp, species).unwrap());
    genes[wk] = Gene {
        first: s.allele(wk, wa).unwrap(),
        second: s.allele(wk, wb).unwrap(),
    };
    Genome {
        genes,
        identified: (1 << s.loci.len()) - 1,
    }
}
fn hex(g: &Genome) -> String {
    bee_genome_bytes(g)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[test]
fn manifest_parts_and_power_wiring() {
    assert_eq!(MANIFEST.id, "culture");
    assert_eq!(MANIFEST.namespaces, &["culture"]);
    assert_eq!(MANIFEST.domains, &[CULTURE_ID]);
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());
    assert_eq!(PART_BLOCKS.len(), Part::ALL.len());
    assert_eq!(PART_SCAN_MS, 5_000);
    assert!(SUPPLY_BATCH > 0 && !SUPPLY_ITEMS.is_empty());

    let mut lab = Lab::new(7);
    let p = BlockPos::new(0, 0, 0);
    let c = xyz(p);
    lab.cmd(&format!("place {c}"));
    assert!(lab.view(p).demand_per_s() > 0 && lab.view(p).powered());
    lab.batch(&c, &["power 0"]);
    assert!(!lab.view(p).powered());
    lab.batch(&c, &["power 1"]);
    assert!(lab.view(p).powered());
    let before = lab.world.digest();
    assert!(!lab.submit(&format!("power {c} 2")));
    assert_eq!(lab.world.digest(), before);
}

#[test]
fn strain_chain_preview_and_milestone_wiring() {
    let mut lab = Lab::new(11);
    let p = BlockPos::new(0, 0, 0);
    let c = xyz(p);
    lab.cmd(&format!("place {c}"));
    lab.attach(p, &["base:ferment_vat", "base:culture_vat_t3"]);
    assert_eq!(lab.view(p).parts, vec![Part::Ferment, Part::Culture]);

    // 菌株链：纤维素菌把木屑转为生物质，换接种培养菌后直接消耗该生物质产出培养基。
    lab.batch(&c, &["inoculate cellulose", "stock sawdust 8"]);
    lab.batch(&c, &["power 1", "temp 3"]);
    lab.world.advance(360_000).unwrap();
    let v = lab.view(p);
    assert!(v.milestones.cultured && v.stock.get("biomass").copied().unwrap_or(0) >= 2);
    lab.batch(&c, &["remove", "inoculate culture", "temp 2"]);
    lab.world.advance(240_000).unwrap();
    assert!(
        lab.view(p)
            .stock
            .get("culture_medium")
            .copied()
            .unwrap_or(0)
            >= 1
    );

    let (m, f) = (
        bee("field", "work70", "work100"),
        bee("shade", "work70", "work100"),
    );
    assert!(lab.view(p).preview_first_pair(&[], false).is_none());
    let (lq, ld) = (
        format!("load queen {}", hex(&m)),
        format!("load drone {}", hex(&f)),
    );
    lab.batch(&c, &[&lq, &ld]);
    let s = bee_schema();
    let wk = s.locus("work").unwrap();
    let target = [Target {
        locus: wk,
        want: Want::Expressed(s.allele(wk, "work100").unwrap()),
    }];
    let v = lab.view(p);
    let exp = preview_cross(&m, &f, &target, false);
    assert_eq!(v.preview_first_pair(&target, false), Some(exp));
    assert!(!v.preview_mutation_rows(&m, &f, &BTreeSet::new()).is_empty());
    assert!(!v.key_loci_complete());
}

#[test]
fn state_codec_roundtrip_and_rejects_bad_payloads() {
    let mut lab = Lab::new(23);
    let p = BlockPos::new(0, 0, 0);
    let c = xyz(p);
    lab.setup(p, "cellulose");
    let sh = hex(&bee("field", "work100", "work100"));
    lab.batch(
        &c,
        &[&format!("sample {sh} work"), &format!("load queen {sh}")],
    );
    lab.world.advance(360_500).unwrap();
    let m = lab.view(p).milestones;
    assert!(m.cultured && m.sampled && m.archived);

    let mut store = SpyStore::default();
    lab.world.save(&mut store).unwrap();
    let dkey = CULTURE_ID.replace(':', "-");
    let key = store.0.keys().find(|k| k.contains(&dkey)).cloned().unwrap();
    let raw = store.0[&key].clone();
    let mut restored = Lab::new(23);
    restored.world.load(&mut store).unwrap();
    assert_eq!(restored.world.digest(), lab.world.digest());
    assert_eq!(restored.view(p), lab.view(p));

    let flip = |i: usize, mask: u8| {
        let mut b = raw.clone();
        b[i] ^= mask;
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
        assert!(Lab::new(23).world.load(&mut bad_store).is_err());
    }
}

#[test]
fn step_size_independent_determinism() {
    let total = 185_500_u64;
    let build = || {
        let mut lab = Lab::new(31);
        let p = BlockPos::new(0, 0, 0);
        lab.setup(p, "cellulose");
        let sh = hex(&bee("field", "work100", "work100"));
        lab.cmd(&format!("sample {} {sh} work", xyz(p)));
        lab.world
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
    let snap = |w: &World| {
        let mut s = SpyStore::default();
        w.save(&mut s).unwrap();
        s.0
    };
    let r1 = snap(&single);
    assert_eq!(snap(&fixed), r1);
    assert_eq!(snap(&mixed), r1);
}

#[test]
fn far_coord_64bit_isolation() {
    let mut lab = Lab::new(41);
    let (east, west) = (BlockPos::new(FAR, 128, -FAR), BlockPos::new(-FAR, -64, FAR));
    let (ec, wc) = (xyz(east), xyz(west));
    lab.cmd(&format!("place {ec}"));
    lab.cmd(&format!("place {wc}"));
    lab.attach(east, &PART_BLOCKS);
    lab.batch(
        &ec,
        &["inoculate lactic", "stock milk 4", "power 1", "temp 2"],
    );
    lab.batch(&wc, &["power 0"]);
    lab.world.advance(240_000).unwrap();

    let (ev, wv) = (lab.view(east), lab.view(west));
    assert!(ev.milestones.cultured && ev.energy > 0);
    assert_eq!(ev.stock.get("cheese"), Some(&2));
    assert_eq!((wv.colony, wv.energy), (0, 0));
    assert!(wv.stock.is_empty() && !wv.milestones.cultured);

    let mut store = SpyStore::default();
    lab.world.save(&mut store).unwrap();
    let mut copy = Lab::new(41);
    copy.world.load(&mut store).unwrap();
    assert_eq!(copy.world.digest(), lab.world.digest());
    assert_eq!(copy.view(east).stock.get("cheese"), Some(&2));
    assert_eq!(copy.view(west).colony, 0);
}
