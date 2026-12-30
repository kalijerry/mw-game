//! 模组层温室站点、种质库、控制器联动、编解码拒收、步长确定性与 64 位远坐标隔离测试。
use mw_mod_farm::{
    AgriVictoryInput, FarmModule, FarmSnapshot, GreenhouseSnapshot, GreenhouseStationModule,
    GreenhouseView, Pos, FARM_ID, GREENHOUSE_STATION_ID as GH_ID,
};
use mw_runtime::sites::{supply_link::Piped, world_link::Stocked};
use mw_runtime::{
    BlockPos, Coord, MemoryStore, ModuleSet, RawCmd, StateStore, System, World, WorldConfig,
};

const FAR_X: Coord = 10_000_000_000;
const FAR_Z: Coord = -8_000_000_000;
const FAR: BlockPos = BlockPos::new(FAR_X, 64, FAR_Z);
const GROW_MOD: &str = "greenhouse_module_growth_t3";
const HARV_MOD: &str = "greenhouse_module_harvest_t4";

fn far(dx: Coord, y: Coord, dz: Coord) -> BlockPos {
    BlockPos::new(FAR_X + dx, y, FAR_Z + dz)
}

fn mk_world(is_farm: bool, threads: usize) -> World {
    let mut s = ModuleSet::new();
    if is_farm {
        s.add(FarmModule);
    } else {
        s.add(GreenhouseStationModule);
    }
    let tick_ms = if threads == 1 { 50 } else { 1000 };
    s.build(WorldConfig {
        threads,
        seed: 6374,
        tick_ms,
    })
    .unwrap()
}

struct Rig {
    w: World,
    op: u64,
}

impl Rig {
    fn new(is_farm: bool, threads: usize) -> Self {
        Self {
            w: mk_world(is_farm, threads),
            op: 0,
        }
    }
    fn send(&mut self, tgt: &str, line: String) -> bool {
        self.op += 1;
        let expected_revision = self.w.revision(tgt).unwrap();
        let payload = line.into_bytes();
        self.w
            .submit(RawCmd {
                target: tgt.into(),
                expected_revision,
                op: self.op,
                player: 1,
                payload,
            })
            .is_ok()
    }
    fn gh(&mut self, cmd: &str, p: BlockPos, arg: &str) -> bool {
        self.send(
            GH_ID,
            format!("{cmd} {} {} {} {arg}", p.x, p.y, p.z)
                .trim_end()
                .into(),
        )
    }
    fn farm(&mut self, line: &str) -> bool {
        self.send(FARM_ID, line.into())
    }
    fn fv(&self) -> &FarmSnapshot {
        self.w.snapshot::<FarmSnapshot>().unwrap().1
    }
    fn gv(&self, p: BlockPos) -> &GreenhouseView {
        &self.w.snapshot::<GreenhouseSnapshot>().unwrap().1[&p]
    }
    fn step_by(&mut self, mut left: u64, step: u64) {
        while left > 0 {
            let dt = left.min(step);
            self.w.advance(dt).unwrap();
            left -= dt;
        }
    }
}

fn reject_corrupt(store: &MemoryStore, domain: &str, mut mk: impl FnMut() -> World) {
    let key = domain.replace(':', "-");
    let raw = store.clone().read_state(&key).unwrap().unwrap();
    let (mid, last) = (raw.len() / 2, raw.len() - 1);
    let mut flip = raw.clone();
    flip[mid] ^= 0xff;
    let mut tail = raw.clone();
    tail.push(0xaa);
    for bad in [&[][..], &raw[..mid], &raw[..last], &flip, &tail] {
        let mut s = store.clone();
        s.write_state(&key, bad).unwrap();
        assert!(mk().load(&mut s).is_err(), "域 {domain} 应拒收损坏存档");
    }
}

#[test]
fn station_seedbank_modules_and_stocked_wiring() {
    let (p3, p4) = (FAR, far(16, 64, 0));
    let mut r = Rig::new(false, 1);
    assert!(r.gh("place", p3, "3") && r.gh("place", p4, "4"));
    // 3 档拒绝收获模块，4 档允许装卸并同步 Stocked 契约。
    assert_eq!(r.gv(p3).accepts(HARV_MOD), 0);
    assert!(!r.gh("store", p3, &format!("{HARV_MOD} 1")));
    assert_eq!(r.gv(p4).accepts(HARV_MOD), 1);
    assert_eq!(r.gv(p4).accepts(GROW_MOD), 2);
    assert!(r.gh("store", p4, &format!("{GROW_MOD} 1")));
    assert!(r.gh("store", p4, &format!("{HARV_MOD} 1")));
    let v4 = r.gv(p4);
    assert_eq!((v4.farm.modules.growth, v4.farm.modules.harvest), (1, true));
    assert_eq!(v4.held().len(), 2);
    assert!(r.gh("gh_module", p4, "remove growth"));
    assert_eq!(r.gv(p4).accepts(GROW_MOD), 2);
    assert!(r.gv(p4).stock().contains(&(GROW_MOD.into(), 1)));
    assert!(r.gh("choose", p4, "base:crop_rye"));
    assert_eq!(r.gv(p4).choice, "base:crop_rye");
    assert!(!r.gh("choose", p4, "base:crop_unknown"));
    // 补给、播种、收获、取种、杂交：unbank 导出性状最低的一粒，收获仓留 1 件供取种。
    assert!(r.gh("supply", p3, "40 1000000") && r.gh("plant", p3, ""));
    assert_eq!(r.gv(p3).diagnostics.len(), 1);
    r.w.advance(3_600_000).unwrap();
    let got = r.gv(p3).farm.outputs["base:produce_wheat"];
    assert!(got > 1);
    assert!(r
        .gv(p3)
        .stock()
        .contains(&("produce_wheat".into(), got - 1)));
    assert!(r.gh("extract", p3, "base:crop_wheat"));
    assert!(r.gh("store", p3, "seed_wheat 2"));
    assert!(r.gh("breed", p3, "base:crop_wheat 0 0 0 base:crop_wheat 2 2 2"));
    assert_eq!(r.gv(p3).farm.seeds.values().sum::<u64>(), 4);
    assert!(r.gh("unbank", p3, ""));
    assert!(!r
        .gv(p3)
        .farm
        .seeds
        .contains_key(&("base:crop_wheat".into(), 0, 0, 0)));
    assert!(!r.gh("unload", p3, "seed_wheat 2"));
    assert!(r.gh("unload", p3, "seed_wheat 1"));
}

#[test]
fn controller_shift_and_module_bounds_in_farm_module() {
    let mut r = Rig::new(true, 1);
    for cmd in ["shift 1 1", "gh_module add growth", "gh_module add growth"] {
        assert!(r.farm(cmd));
    }
    assert!(!r.farm("gh_module add harvest"));
    assert_eq!(r.fv().power_w, 64);
    assert!(r.farm("controller 4"));
    assert_eq!((r.fv().tier, r.fv().shift), (4, (0, 0)));
    assert_eq!(r.fv().modules.growth, 0);
    assert!(r.farm("shift 2 -2") && !r.farm("shift 3 0"));
    assert!(r.farm("gh_module add harvest") && r.farm("controller 3"));
    assert_eq!((r.fv().tier, r.fv().modules.harvest), (3, false));
    assert!(r.farm("greenhouse 0 base:crop_wheat 2") && !r.farm("controller 4"));
}

#[test]
fn farm_system_codec_roundtrip_and_rejections() {
    let mut sys = FarmModule::system(6374).unwrap();
    let fp = format!("{FAR_X},64,{FAR_Z}");
    let fc = format!("{},64,{FAR_Z}", FAR_X + 1);
    let cmds = [
        format!("till {fp}"),
        format!("plant {fp} base:crop_wheat"),
        format!("cross {fc}"),
        "controller 4".into(),
        "gh_module add growth".into(),
        "gh_module add harvest".into(),
        "greenhouse 31 base:crop_wheat 2".into(),
        "supply 10 50000".into(),
        "wild berry".into(),
    ];
    for c in &cmds {
        sys.command(1_000, c.as_bytes()).unwrap();
    }
    let m = sys.snapshot().milestone();
    let _ = sys.record_victory(&AgriVictoryInput::default().with_farm(&m));
    assert!(sys.command(1_000, &[0xff, 0xfe]).is_err());
    assert!(sys.command(999, b"wild berry").is_err());
    let (ver, bytes) = (sys.version(), sys.save());
    let restored = sys.restore(ver, &bytes).unwrap();
    assert_eq!(restored.snapshot(), sys.snapshot());
    assert_eq!(restored.save(), bytes);
    for bad_ver in [0, 7, 99] {
        assert!(sys.restore(bad_ver, &bytes).is_err());
    }
    let (mid, last) = (bytes.len() / 2, bytes.len() - 1);
    let mut tail = bytes.clone();
    tail.push(0);
    for bad in [&[][..], &bytes[..mid], &bytes[..last], &tail] {
        assert!(sys.restore(ver, bad).is_err());
    }
    let other = FarmModule::system(9999).unwrap();
    assert!(other.restore(ver, &bytes).is_err());
}

#[test]
fn station_and_farm_save_corruption_rejected() {
    let p = far(4, 64, -4);
    let mut sr = Rig::new(false, 1);
    assert!(sr.gh("place", p, "4") && sr.gh("pour", p, "warm_water 1000"));
    assert!(sr.gh("supply", p, "20 500000") && sr.gh("plant", p, ""));
    sr.w.advance(100_000).unwrap();
    let mut ss = MemoryStore::default();
    sr.w.save(&mut ss).unwrap();
    let mut reloaded = Rig::new(false, 4);
    reloaded.w.load(&mut ss).unwrap();
    assert_eq!(reloaded.w.digest(), sr.w.digest());
    assert_eq!(reloaded.gv(p).thirst(), sr.gv(p).thirst());
    reject_corrupt(&ss, GH_ID, || mk_world(false, 1));
    let mut fr = Rig::new(true, 1);
    assert!(fr.farm("supply 10 50000") && fr.farm("greenhouse 0 base:crop_wheat 2"));
    let mut fs = MemoryStore::default();
    fr.w.save(&mut fs).unwrap();
    reject_corrupt(&fs, FARM_ID, || mk_world(true, 1));
}

#[test]
fn step_size_and_thread_count_determinism() {
    let cell = format!("{FAR_X},64,{FAR_Z}");
    let mut base_f = None;
    for (threads, step) in [(1, 600_000), (1, 1_000), (4, 250)] {
        let mut r = Rig::new(true, threads);
        assert!(r.farm(&format!("plant {cell} base:crop_wheat")));
        for c in [
            "controller 4",
            "gh_module add growth",
            "supply 20 500000",
            "wild berry",
        ] {
            assert!(r.farm(c));
        }
        assert!(r.farm("greenhouse 10 base:crop_wheat 3"));
        r.step_by(600_000, step);
        assert_eq!(*base_f.get_or_insert(r.w.digest()), r.w.digest());
    }
    let p = far(8, 64, 8);
    let mut base_g = None;
    for (threads, step) in [(1, 600_000), (4, 500)] {
        let mut r = Rig::new(false, threads);
        assert!(r.gh("place", p, "3") && r.gh("supply", p, "40 1000000") && r.gh("plant", p, ""));
        r.step_by(600_000, step);
        assert_eq!(*base_g.get_or_insert(r.w.digest()), r.w.digest());
    }
}

#[test]
fn far_64bit_coord_isolation_for_stations_and_plots() {
    let (p0, pp, pn) = (
        BlockPos::new(0, 0, 0),
        FAR,
        BlockPos::new(-FAR_X, 128, -FAR_Z),
    );
    let mut r = Rig::new(false, 1);
    for (p, tier) in [(p0, "3"), (pp, "4"), (pn, "3")] {
        assert!(r.gh("place", p, tier));
    }
    assert!(r.gh("pour", pp, "warm_water 500") && r.gh("choose", pn, "base:crop_rye"));
    let mut store = MemoryStore::default();
    r.w.save(&mut store).unwrap();
    let mut loaded = Rig::new(false, 4);
    loaded.w.load(&mut store).unwrap();
    let (w0, wp, wn) = (loaded.gv(p0), loaded.gv(pp), loaded.gv(pn));
    assert_eq!(
        (
            w0.farm.stock.warm_ml,
            wp.farm.stock.warm_ml,
            wn.farm.stock.warm_ml
        ),
        (0, 500, 0)
    );
    assert_eq!(w0.choice, "base:crop_wheat");
    assert_eq!(wn.choice, "base:crop_rye");
    let mut fr = Rig::new(true, 1);
    assert!(fr.farm("till 0,0,0") && fr.farm(&format!("till {FAR_X},64,{FAR_Z}")));
    assert!(fr.farm("untill 0,0,0"));
    assert!(!fr.fv().tilled.contains_key(&Pos::new(0, 0, 0)));
    assert!(fr.fv().tilled.contains_key(&Pos::new(FAR_X, 64, FAR_Z)));
}
