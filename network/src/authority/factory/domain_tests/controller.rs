//! 控制器在服务端搬运：箱子内容每步中途从服务端刷新，搬运不能被盖掉或重复。

use super::super::FactoryHost;
use super::{plan, registry, POS};
use crate::authority::pack_wire;
use crate::authority::terrain::TerrainSnapshot;
use mw_mod_containers::{Chest, Containers};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, AIR};
use std::collections::BTreeMap;
use std::sync::Arc;

const CABLE: BlockPos = BlockPos::new(POS.x + 1, POS.y, POS.z);
const SOURCE: BlockPos = BlockPos::new(POS.x, POS.y, POS.z + 1);
const TARGET: BlockPos = BlockPos::new(POS.x + 2, POS.y, POS.z);

fn snapshot() -> TerrainSnapshot {
    let reg = registry();
    let mut chunk = Chunk::filled(AIR);
    for (name, at) in [
        ("base:controller", POS),
        ("base:control_cable", CABLE),
        ("base:chest", SOURCE),
        ("base:chest", TARGET),
    ] {
        chunk.set(at.local(), reg.lookup(name).unwrap());
    }
    TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
    }
}

#[test]
fn moving_between_server_chests_keeps_every_item_exactly_once() {
    let plan = plan();
    let (items, recipes) = pack_wire::build(&plan).unwrap();
    let coal = items.id("coal").unwrap();
    let mut server = Containers::new(Arc::new(pack_wire::build(&plan).unwrap().0));
    let mut full = vec![None; 27];
    full[0] = Some(mw_items::ItemStack::new(coal, 20));
    server.set_slots([SOURCE.x, SOURCE.y, SOURCE.z], full);
    server.set_slots([TARGET.x, TARGET.y, TARGET.z], vec![None; 27]);
    let mut host = FactoryHost::open(&registry(), items, &recipes, 1, None, 0).expect("factory");
    let (terrain, revs) = (snapshot(), BTreeMap::from([([0, 0, 0], 1)]));
    host.step_chests(&terrain, &revs, 0, &mut server).unwrap();
    for spec in [
        "ctl:program:every(1, function()\n  move(\"a\", \"b\", { batch = 5 })\nend)\n".to_owned(),
        format!("ctl:name:{},{},{}:a", SOURCE.x, SOURCE.y, SOURCE.z),
        format!("ctl:name:{},{},{}:b", TARGET.x, TARGET.y, TARGET.z),
    ] {
        host.state.industry.configure(POS, &spec).unwrap();
    }
    let count = |server: &Containers, p: BlockPos| {
        server
            .get([p.x, p.y, p.z])
            .map_or(0, |c| c.count_of(coal.0))
    };
    for now in (100..=6_000).step_by(100) {
        host.step_chests(&terrain, &revs, now, &mut server).unwrap();
        let total = count(&server, SOURCE) + count(&server, TARGET);
        assert_eq!(total, 20, "{now} 毫秒");
    }
    assert_eq!((count(&server, SOURCE), count(&server, TARGET)), (0, 20));
}

/// 一只箱子出矿、一只出煤，熔炉接在控制器上：矿进原料格，煤进燃料格，锭从成品格取回。
#[test]
fn a_controller_feeds_a_furnace_and_collects_the_ingots() {
    let plan = plan();
    let (items, recipes) = pack_wire::build(&plan).unwrap();
    let [ore, coal, ingot] = ["iron_ore", "coal", "iron_ingot"].map(|k| items.id(k).expect("物品"));
    let server_items = Arc::new(pack_wire::build(&plan).unwrap().0);
    let mut server = Containers::new(server_items);
    let furnace = [TARGET.x, TARGET.y, TARGET.z];
    let fuel = BlockPos::new(CABLE.x, CABLE.y, CABLE.z + 1);
    let output = BlockPos::new(CABLE.x, CABLE.y + 1, CABLE.z);
    let at = |p: BlockPos| [p.x, p.y, p.z];
    for (pos, held) in [
        (SOURCE, Some((ore, 3))),
        (fuel, Some((coal, 2))),
        (output, None),
    ] {
        let mut slots = vec![None; 27];
        slots[0] = held.map(|(i, n)| mw_items::ItemStack::new(i, n));
        server.set_slots(at(pos), slots);
    }
    let slots = vec![None; mw_mod_containers::FURNACE_SLOTS];
    server.insert(
        furnace,
        Chest::furnace(slots, Default::default(), server.items().clone()),
    );
    let mut host = FactoryHost::open(&registry(), items, &recipes, 1, None, 0).expect("factory");
    let reg = registry();
    let mut terrain = snapshot();
    let chunk = terrain.chunks.get_mut(&ChunkPos::new(0, 0, 0)).unwrap();
    for (name, pos) in [
        ("base:furnace", TARGET),
        ("base:chest", fuel),
        ("base:chest", output),
    ] {
        chunk.set(pos.local(), reg.lookup(name).unwrap());
    }
    let revs = BTreeMap::from([([0, 0, 0], 1)]);
    host.step_chests(&terrain, &revs, 0, &mut server).unwrap();
    let program = "ctl:program:every(1, function()\n  move(\"ore\", \"furnace\")\n  move(\"fuel\", \"furnace\")\n  move(\"furnace\", \"out\")\nend)\n";
    host.state.industry.configure(POS, program).unwrap();
    for (label, pos) in [
        ("ore", SOURCE),
        ("fuel", fuel),
        ("furnace", TARGET),
        ("out", output),
    ] {
        let spec = format!("ctl:name:{},{},{}:{label}", pos.x, pos.y, pos.z);
        host.state.industry.configure(POS, &spec).unwrap();
    }
    // 熔炼在服务端由容器域补算，这里按同样的步长直接推进。
    for now in (500..=6_000).step_by(500) {
        for pos in host.furnaces_to_catch_up() {
            server.advance_furnace(pos, &recipes, 500);
        }
        host.step_chests(&terrain, &revs, now, &mut server).unwrap();
    }
    let slots = server.get(furnace).unwrap().slots().to_vec();
    assert_eq!(
        slots[2].map(|s| s.item),
        Some(coal),
        "煤在燃料格：{slots:?}"
    );
    for now in (6_500..=60_000).step_by(500) {
        for pos in host.furnaces_to_catch_up() {
            server.advance_furnace(pos, &recipes, 500);
        }
        host.step_chests(&terrain, &revs, now, &mut server).unwrap();
    }
    let got = server.get(at(output)).map_or(0, |c| c.count_of(ingot.0));
    assert_eq!(got, 3, "三块矿烧出三个锭");
}

#[test]
fn saved_program_at_source_limit_still_loads_and_rejects_resubmission() {
    use crate::authority::AuthorityCommand;
    use mw_save::{ChunkStore, DirStore};

    // 64 行各 63 字节，加首尾 25 字节。首行 19 个三字节字和一个双字节字再加 39。
    let line = format!("  move(\"{}\", \"{}\")\n", "a".repeat(24), "b".repeat(24));
    let label = format!("{}éaaaa", "铜".repeat(19));
    let body = line.repeat(64).replacen(&"a".repeat(24), &label, 1);
    let source = format!("every(1, function()\n{body}end)\n");
    assert_eq!(source.len(), 4096);
    let spec = format!("ctl:program:{source}");
    let reg = registry();
    let open = || {
        let (items, recipes) = pack_wire::build(&plan()).unwrap();
        let mut host = FactoryHost::open(&reg, items, &recipes, 1, None, 0).unwrap();
        host.step(&snapshot(), &BTreeMap::from([([0, 0, 0], 1)]), 0)
            .unwrap();
        host
    };
    let dir = tempfile::tempdir().unwrap();
    {
        let mut host = open();
        let industry = &mut host.state.industry;
        industry.configure(POS, &spec).unwrap();
        for x in 0..128 {
            industry
                .configure(POS, &format!("ctl:name:{x},0,0:a"))
                .unwrap();
        }
        assert!(industry.configure(POS, "ctl:name:128,0,0:b").is_err());
        industry.configure(POS, "ctl:name:0,0,0:").unwrap();
        industry.configure(POS, "ctl:name:128,0,0:b").unwrap();
        let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();
        store.begin_batch();
        industry.save_transit(&mut store).unwrap();
        store.flush().unwrap();
    }
    let mut store = DirStore::open(dir.path(), &reg).unwrap();
    let mut host = open();
    let industry = &mut host.state.industry;
    industry.load_transit(&mut store).unwrap();
    let loaded = industry.config_of(POS);
    assert_eq!(loaded[0], spec);
    assert!(loaded.iter().any(|row| row == "ctl:at:128,0,0:b"));
    assert!(AuthorityCommand::check_factory_setting(&loaded[0]).is_err());
    assert_eq!(industry.config_of(POS), loaded);
}
