//! 客户端玩法层终局机器、星锻配方、发射总装与步长确定性接线测试。
#![forbid(unsafe_code)]
#![cfg(feature = "factory")]

use mw_content::endgame_forge_recipes::FORGE_RECIPES;
use mw_factory_host::FactoryState;
use mw_items::Kind;
use mw_machine::ItemIo;
use mw_mod_logistics::site::Containers;
use mw_mod_structure::{gyro_forge_blueprint, Slot};
use mw_packs::Edition;
use mw_play::window_text::status_text;
use mw_play::{default_blocks, default_items, edition_items, station_book, WindowState};
use mw_world::{BlockPos, BlockRegistry, Chunk, Coord, Registry, World, AIR};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const FAR: BlockPos = BlockPos::new(5_000_000_003, 4, -5_000_000_005);

fn far(dx: Coord, dy: Coord, dz: Coord) -> BlockPos {
    BlockPos::new(FAR.x + dx, FAR.y + dy, FAR.z + dz)
}

struct Scene {
    reg: Arc<Registry>,
    world: World,
    state: FactoryState,
    cont: Containers,
}

impl Scene {
    fn new() -> Self {
        let reg = Arc::new(default_blocks().unwrap());
        let (items, recipes) = default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let mut world = World::new();
        for cx in [-1_i64, 0, 1] {
            for cz in [-1_i64, 0, 1] {
                world.insert_chunk(far(cx * 16, 0, cz * 16).chunk(), Chunk::filled(AIR));
            }
        }
        world.drain_events();
        let cont = Containers::new(&*reg, 64);
        Self {
            reg,
            world,
            state,
            cont,
        }
    }

    fn put(&mut self, pos: BlockPos, name: &str) {
        let id = if name == "air" {
            AIR
        } else {
            self.reg.lookup(&format!("base:{name}")).unwrap()
        };
        self.world.set_block_with(pos, id, &*self.reg);
        let ev = self.world.drain_events();
        self.state.on_events(&self.world, &ev, &mut self.cont);
    }
    fn set_rec(&mut self, pos: BlockPos, r: Option<u32>) -> Result<(), String> {
        self.state.industry.set_machine_recipe(pos, r)
    }
    fn item(&self, k: &str) -> u32 {
        self.state.industry.items().id(k).unwrap().0
    }
}

#[test]
fn endgame_machines_register_reject_bad_recipes_and_diagnose_missing() {
    let (items, recipes) = default_items().unwrap();
    let made: BTreeSet<_> = recipes
        .all()
        .iter()
        .filter(|r| r.station == "dense_compressor")
        .map(|r| items.get(r.output.item).key.as_str())
        .filter(|&k| k != "compressed_ash")
        .collect();
    for k in ["iron", "copper", "tin", "zinc", "nickel"] {
        assert!(made.contains(format!("bulk_compact_{k}").as_str()));
    }
    assert_eq!(made.len(), 5);

    let key = |id| items.get(id).key.as_str();
    for (id, ins, te, out) in [
        (
            "shardm_endgame_bulk_compact_iron",
            vec![("iron_ingot", 10_000)],
            (100_000, 8_000),
            ("bulk_compact_iron", 1),
        ),
        (
            "shardm_endgame_star_fuel",
            vec![("star_fuel_feedstock", 100), ("stellar_particle", 1)],
            (20_000, 2_400),
            ("star_core_fuel", 50),
        ),
    ] {
        let r = recipes.get(id).unwrap();
        let Kind::Process {
            inputs,
            time_ms,
            energy,
        } = &r.kind
        else {
            panic!("{id}")
        };
        let got: Vec<_> = inputs.iter().map(|s| (key(s.item), s.count)).collect();
        assert_eq!((got, (*time_ms, *energy)), (ins, te), "{id}");
        assert_eq!((key(r.output.item), r.output.count), out);
    }
    for r in recipes.all() {
        let k = key(r.output.item);
        let bad = ["dense_core_", "bearing_core_", "thermal_core_"]
            .iter()
            .any(|p| k.starts_with(p));
        assert!(k == "dense_core_unsealer" || !bad, "{} -> {k}", r.id);
    }

    let mut s = Scene::new();
    let (comp, synth, stone) = (far(0, 0, 0), far(12, 0, 0), far(0, 0, 12));
    s.put(comp, "dense_compressor");
    s.put(synth, "star_fuel_synthesizer");
    s.put(stone, "stone");
    let ind = &s.state.industry;
    assert!(ind.is_machine(comp) && ind.is_machine(synth));
    assert!(s.state.machine_window(stone, 1).is_none());
    assert!(s.state.machine_window(far(-64, 0, -64), 1).is_none());
    let (cr, sr) = (
        ind.machine_recipe_options(comp)[0],
        ind.machine_recipe_options(synth)[0],
    );
    assert_ne!(cr, sr);
    assert!(s.set_rec(stone, Some(sr)).is_err() && s.set_rec(far(-64, 0, -64), None).is_err());
    assert!(s.set_rec(synth, Some(u32::MAX)).is_err() && s.set_rec(synth, Some(cr)).is_err());
    assert!(s.set_rec(comp, Some(sr)).is_err());
    s.set_rec(synth, Some(sr)).unwrap();
    let w1 = s.state.machine_window(synth, 3).unwrap();
    s.set_rec(synth, Some(sr)).unwrap();
    assert_eq!(w1, s.state.machine_window(synth, 3).unwrap());
    // 终局设备缺少控制柜配套时返回 Idle 与原因码 23，并输出非空状态诊断文字。
    assert_eq!((w1.state, w1.reason), (WindowState::Idle, 23));
    assert!(!status_text(&w1, &|k| k.into()).is_empty());
    s.set_rec(synth, None).unwrap();
    assert_eq!(s.state.machine_window(synth, 4).unwrap().choice, None);
    s.put(synth, "air");
    assert!(!s.state.industry.is_machine(synth));
}

#[test]
fn star_forge_recipes_and_gyro_forge_blueprint_wire_into_catalog() {
    let (items, recipes) = default_items().unwrap();
    let reg = default_blocks().unwrap();
    let has = |k: &str, c: Option<u64>, st: Option<&str>| {
        let Some(id) = items.id(k) else { return false };
        recipes.all().iter().any(|r| {
            r.output.item == id
                && c.is_none_or(|n| u64::from(r.output.count) == n)
                && st.is_none_or(|s| r.station == s)
        })
    };
    assert!(FORGE_RECIPES.iter().all(|&(made, count, _)| has(
        made,
        Some(count),
        Some("assembler")
    )));
    assert!(has("star_forge_core_controller", None, None));
    assert!(items.id("nonexistent_endgame_part").is_none());

    let forge = gyro_forge_blueprint(&reg).unwrap();
    let mut kinds = BTreeSet::from([forge.controllers.clone()]);
    for cell in &forge.cells {
        let (Slot::Shell { allowed, .. } | Slot::Port { allowed, .. }) = &cell.slot;
        kinds.insert(allowed.clone());
    }
    for kind in kinds {
        let ok = kind.iter().any(|&b| {
            has(
                reg.def(b).unwrap().name.trim_start_matches("base:"),
                None,
                None,
            )
        });
        assert!(ok, "missing blueprint block recipe");
    }
}

#[test]
fn launch_stack_edition_gating_rework_and_batch_booking() {
    let full = edition_items(Edition::Full).unwrap();
    let light = edition_items(Edition::Light).unwrap();
    let uses = |(i, r): &(mw_items::ItemRegistry, mw_items::RecipeRegistry), m: &str, p: &str| {
        let pid = i.id(p).unwrap();
        let rec = &r.makers(i.id(m).unwrap())[0];
        rec.ingredients().iter().any(|x| x.item == pid)
    };
    let lines = [
        "payload_fairing",
        "avionics_bay",
        "upper_turbopump",
        "launch_slot",
    ];
    for m in ["orb_hub", "orb_grid", "orb_air", "orb_lab"] {
        let ship = format!("{m}_ship");
        assert!(lines.iter().all(|p| uses(&full, &ship, p)));
        assert!(lines.iter().all(|p| !uses(&light, &ship, p)));
    }
    assert!(uses(&full, "orb_ice_ship", "launch_slot"));
    assert!(!uses(&light, "orb_ice_ship", "launch_slot"));

    let book = station_book().unwrap();
    let find = |out: &str, from: &str| {
        let has = |v: &[(String, u32)], k: &str| v.iter().any(|x| x.0 == k);
        book.fluids()
            .iter()
            .find(|r| has(&r.items_out, out) && has(&r.items_in, from))
            .unwrap()
    };
    let mut st = BTreeMap::from([("avionics_raw", 4_u32), ("ic_g2_prime", 1)]);
    for (out, from) in [
        ("avionics_bay", "avionics_raw"),
        ("avionics_raw", "avionics_fault"),
    ] {
        let r = find(out, from);
        for (k, n) in &r.items_in {
            let v = st.entry(k.as_str()).or_default();
            *v = v.checked_sub(*n).unwrap();
        }
        for (k, n) in &r.items_out {
            *st.entry(k.as_str()).or_default() += n;
        }
    }
    assert_eq!(
        (st["avionics_bay"], st["avionics_raw"], st["avionics_fault"]),
        (3, 1, 0)
    );
    let rw = find("avionics_raw", "avionics_fault");
    assert!(rw
        .items_in
        .iter()
        .any(|(k, n)| st.get(k.as_str()).copied().unwrap_or(0) < *n));
    let slot = |n: u32| {
        let r = book
            .fluids()
            .iter()
            .find(|r| r.items_out.iter().any(|o| o.0 == "launch_slot" && o.1 == n))
            .unwrap();
        (r.items_in[0].1, r.time_ms)
    };
    let ((s1, t1), (s4, t4)) = (slot(1), slot(4));
    assert!(s4 < s1 * 4 && t4 > t1);
}

#[test]
fn step_size_determinism_and_far_coord_slot_guards() {
    let (mut a, mut b) = (Scene::new(), Scene::new());
    let (synth, stone) = (far(0, 0, 0), far(0, 0, 12));
    a.put(synth, "star_fuel_synthesizer");
    a.put(stone, "stone");
    b.put(synth, "star_fuel_synthesizer");
    assert!(a.state.industry.with_machine(stone, |_| ()).is_none());
    assert!(a
        .state
        .industry
        .with_machine(far(64, 0, -64), |_| ())
        .is_none());
    let (feed, part, fuel) = (
        a.item("star_fuel_feedstock"),
        a.item("stellar_particle"),
        a.item("star_core_fuel"),
    );
    let sr = a.state.industry.machine_recipe_options(synth)[0];
    let z = a.state.industry.with_machine(synth, |m| {
        ItemIo::insert(m, feed, 0);
        m.input.count(feed)
    });
    assert_eq!(z, Some(0));
    for s in [&mut a, &mut b] {
        s.set_rec(synth, Some(sr)).unwrap();
        s.state.industry.with_machine(synth, |m| {
            ItemIo::insert(m, feed, 100);
            ItemIo::insert(m, part, 1);
        });
    }
    (0..30).for_each(|_| a.state.advance(100).unwrap());
    (0..6).for_each(|_| b.state.advance(500).unwrap());
    assert_eq!(
        a.state.machine_window(synth, 1),
        b.state.machine_window(synth, 1)
    );
    assert_eq!(
        a.state
            .industry
            .read_machine(synth, |m| m.output.count(fuel)),
        b.state
            .industry
            .read_machine(synth, |m| m.output.count(fuel))
    );
}
