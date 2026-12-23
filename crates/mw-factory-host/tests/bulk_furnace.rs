//! 并行熔炉（单机与服务端共用 `FactoryState`）：结构成形时一批吞下多份，工时与一份相同。

use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_mod_structure::bulk_furnace_casings;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const CONTROLLER: BlockPos = BlockPos::new(8, 4, 4);

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
}

impl Site {
    fn new() -> Self {
        let mut reg = Registry::new();
        mw_worldgen::palette::Palette::register(&mut reg).unwrap();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        mw_content::shard_extra::register_extra_blocks(
            &mut reg,
            mw_content::shard_items::ENDGAME_GROUPS,
        )
        .unwrap();
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.drain_events();
        let chests = Containers::new(&reg, 64);
        Self {
            reg,
            world,
            state,
            chests,
        }
    }

    fn put(&mut self, pos: BlockPos, name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(pos, id);
    }

    fn flush(&mut self) {
        let events = self.world.drain_events();
        self.state.on_events(&self.world, &events, &mut self.chests);
    }

    fn casings(&mut self) {
        for at in bulk_furnace_casings() {
            self.put(CONTROLLER.offset(at), "bulk_furnace_casing");
        }
    }

    /// 像宿主那样把要换的外观写进世界，再喂回工厂，直到没有可换的。返回写了几格。
    fn dress(&mut self) -> usize {
        let mut wrote = 0;
        for _ in 0..4 {
            let edits = self.state.take_block_edits(&self.world);
            if edits.is_empty() {
                return wrote;
            }
            wrote += edits.len();
            for (pos, id) in edits {
                self.world.set_block(pos, id);
            }
            self.flush();
        }
        panic!("外观一直在换");
    }

    fn name(&self, pos: BlockPos) -> String {
        let id = mw_world::BlockAccess::block(&self.world, pos).unwrap();
        self.reg.def(id).unwrap().name.clone()
    }

    fn id(&self, key: &str) -> mw_items::ItemId {
        self.state.industry.items().id(key).unwrap()
    }
}

#[test]
fn a_formed_furnace_reports_its_tier_size_and_an_unformed_one_does_not() {
    let mut s = Site::new();
    s.put(CONTROLLER, "bulk_furnace_t2");
    s.flush();
    assert_eq!(s.state.bulk_furnaces.runs(CONTROLLER), None);
    s.casings();
    s.flush();
    assert_eq!(s.state.bulk_furnaces.runs(CONTROLLER), Some(32_768));
    s.put(CONTROLLER.offset([3, 2, 1]), "stone");
    s.flush();
    assert_eq!(s.state.bulk_furnaces.runs(CONTROLLER), None);
}

/// 锡矿熔锭每份 1 出 1、4 秒、不耗电。一型一批 4096 份，10000 块矿分 4096、4096、1808 三批。
#[test]
fn a_formed_furnace_smelts_a_whole_batch_in_one_recipe_time() {
    let mut s = Site::new();
    s.put(CONTROLLER, "bulk_furnace_t1");
    s.casings();
    s.flush();
    let (ore, ingot) = (s.id("tin_ore"), s.id("ingot_tin"));
    let industry = &mut s.state.industry;
    industry.with_machine(CONTROLLER, |m| m.input.insert(ore.0, 10_000));
    let out = |s: &Site| {
        let read = |m: &mw_machine::Machine| m.output.count(ingot.0);
        s.state.industry.read_machine(CONTROLLER, read).unwrap()
    };
    let mut seen = Vec::new();
    for _ in 0..16 {
        s.state.advance(1000).unwrap();
        s.flush();
        if seen.last() != Some(&out(&s)) {
            seen.push(out(&s));
        }
    }
    assert_eq!(seen, [0, 4096, 8192, 10_000]);
}

/// 外壳共 7×6×9 − 5×4×7 = 238 格，连控制器一起换外观；拆一格后剩下的 237 格换回来。
#[test]
fn a_formed_furnace_changes_look_as_a_whole_and_back() {
    let mut s = Site::new();
    s.put(CONTROLLER, "bulk_furnace_t3");
    s.casings();
    s.flush();
    assert_eq!(s.dress(), 238);
    assert_eq!(s.name(CONTROLLER), "base:bulk_furnace_t3_whole");
    let far = CONTROLLER.offset([-3, 5, 8]);
    assert_eq!(s.name(far), "base:bulk_furnace_casing_whole");
    assert_eq!(s.state.bulk_furnaces.runs(CONTROLLER), Some(262_144));
    assert_eq!(s.state.whole_home(far), CONTROLLER);
    // 换外观不丢机器里的东西。
    let ore = s.id("tin_ore");
    let industry = &mut s.state.industry;
    industry.with_machine(CONTROLLER, |m| m.input.insert(ore.0, 500));

    s.world.set_block(far, AIR);
    s.flush();
    assert_eq!(s.dress(), 237);
    assert_eq!(s.name(CONTROLLER), "base:bulk_furnace_t3");
    assert_eq!(s.state.bulk_furnaces.runs(CONTROLLER), None);
    let side = CONTROLLER.offset([3, 2, 4]);
    assert_eq!(s.name(side), "base:bulk_furnace_casing");
    assert_eq!(s.state.whole_home(side), side);
    let read = |m: &mw_machine::Machine| m.input.count(ore.0);
    assert_eq!(s.state.industry.read_machine(CONTROLLER, read), Some(500));
}
