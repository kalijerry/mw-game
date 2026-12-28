//! 多级萃取线（单机与服务端共用 `FactoryState`）：级数够才开工，直线接才算数。

use mw_content::chem_fluid_id;
use mw_factory_host::FactoryState;
use mw_machine::ItemIo;
use mw_mod_logistics::site::Containers;
use mw_world::{coord, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
}

fn at(x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos::new(coord(x), coord(y), coord(z))
}

const HEAD_X: i32 = 2;

impl Site {
    /// 头槽在 x=2，脚下铺电缆接创造电源。
    fn new() -> Self {
        let mut reg = Registry::new();
        mw_worldgen::palette::Palette::register(&mut reg).unwrap();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        mw_content::whole_machines::register_blocks(&mut reg).unwrap();
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let mut world = World::new();
        for x in 0..=4 {
            world.insert_chunk(ChunkPos::new(x, 0, 0), Chunk::filled(AIR));
        }
        world.drain_events();
        let chests = Containers::new(&reg, 64);
        let mut site = Self {
            reg,
            world,
            state,
            chests,
        };
        site.put(at(HEAD_X, 3, 4), "cable_t4");
        site.put(at(HEAD_X, 3, 3), "creative_source");
        site.put(at(HEAD_X, 4, 4), "extraction_head");
        site
    }

    fn put(&mut self, pos: BlockPos, name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(pos, id);
        self.flush();
    }

    fn flush(&mut self) {
        let events = self.world.drain_events();
        self.state.on_events(&self.world, &events, &mut self.chests);
    }

    /// 从头槽往 +x 接第 `from..=to` 级。
    fn stages(&mut self, from: i32, to: i32) {
        for n in from..=to {
            self.put(at(HEAD_X + n, 4, 4), "settler_stage");
        }
    }

    fn count(&self) -> u16 {
        self.state.extraction.stages(at(HEAD_X, 4, 4)).unwrap()
    }

    fn load(&mut self, item: &str, n: u32) {
        let id = self.state.industry.items().id(item).unwrap().0;
        let fill = [("solvent", 4000), ("hydrochloric_acid", 2000)];
        self.state
            .industry
            .shop
            .with_machine(at(HEAD_X, 4, 4), |m| {
                for (tank, (fluid, ml)) in fill.into_iter().enumerate() {
                    let fluid = chem_fluid_id(fluid).unwrap();
                    m.tanks_in[tank].write().unwrap().fill(fluid, ml).unwrap();
                }
                assert_eq!(ItemIo::insert(m, id, n), n);
            })
            .unwrap();
    }

    /// 加一份料液跑半分钟，取走两股出料，返回各多少毫升。
    fn split(&mut self) -> (u32, u32) {
        let feed = chem_fluid_id("zirconium_feed").unwrap();
        let head = at(HEAD_X, 4, 4);
        let shop = &mut self.state.industry.shop;
        shop.with_machine(head, |m| {
            let mut tank = m.tanks_in[0].write().unwrap();
            let room = 1_000 - tank.amount();
            tank.fill(feed, room).unwrap();
        })
        .unwrap();
        self.state.advance(30_000).unwrap();
        self.state
            .industry
            .shop
            .with_machine(head, |m| {
                let mut got = [0, 1].map(|i| {
                    let mut tank = m.tanks_out[i].write().unwrap();
                    let n = tank.amount();
                    tank.drain(n);
                    n
                });
                (std::mem::take(&mut got[0]), got[1])
            })
            .unwrap()
    }

    /// 萃取级的同一种混料能分出几种氧化物，先选要哪一种。
    fn pick(&mut self, out: &str) {
        let out = self.state.industry.items().id(out).unwrap().0;
        let head = at(HEAD_X, 4, 4);
        let shop = &mut self.state.industry.shop;
        let recipes = shop.recipes_at(head);
        let wanted = recipes
            .iter()
            .find(|r| r.outputs.first().is_some_and(|o| o.0 == out))
            .unwrap();
        shop.set_recipe_choice(head, Some(wanted.id)).unwrap();
    }

    fn pin_fine_split(&mut self) {
        let head = at(HEAD_X, 4, 4);
        let shop = &mut self.state.industry.shop;
        let recipes = shop.recipes_at(head);
        let fine = recipes
            .iter()
            .find(|r| r.fluids.outputs.first().is_some_and(|o| o.1 == 900))
            .unwrap();
        shop.set_recipe_choice(head, Some(fine.id)).unwrap();
    }

    fn out(&self, item: &str) -> u32 {
        let id = self.state.industry.items().id(item).unwrap().0;
        self.state
            .industry
            .shop
            .read_machine(at(HEAD_X, 4, 4), |m| m.output.count(id))
            .unwrap()
    }
}

#[test]
fn a_short_line_stands_idle_until_enough_stages_are_added() {
    let need = mw_content::extraction::stage_needs().unwrap();
    let need = i32::from(
        need.iter()
            .find(|n| n.recipe == "stage_samarium")
            .unwrap()
            .stages,
    );
    let mut s = Site::new();
    s.stages(1, need - 1);
    s.load("light_earth_mix", 8);
    s.pick("oxide_samarium");
    s.state.advance(30_000).unwrap();
    assert_eq!(s.out("oxide_samarium"), 0);
    s.stages(need, need);
    s.state.advance(30_000).unwrap();
    assert_eq!((s.out("oxide_samarium"), s.out("oxide_cerium")), (2, 4));
}

/// 同样多的槽，拐个弯就只算直的那一段。
#[test]
fn only_a_straight_run_of_stages_counts() {
    let mut s = Site::new();
    s.stages(1, 6);
    assert_eq!(s.count(), 6);
    for z in 5..=10 {
        s.put(at(HEAD_X + 6, 4, z), "settler_stage");
    }
    assert_eq!(s.count(), 6);
    s.put(at(HEAD_X + 3, 4, 4), "stone");
    assert_eq!(s.count(), 2);
}

/// 锆铪分离是纯流体工序：短线只开得了粗分，接长才开精分，同样的料多出锆和铪。
#[test]
fn a_longer_line_recovers_more_zirconium_and_hafnium() {
    let need = |key: &str| {
        let needs = mw_content::extraction::stage_needs().unwrap();
        i32::from(needs.iter().find(|n| n.recipe == key).unwrap().stages)
    };
    let (short, long) = (need("stage_zirconium_coarse"), need("stage_zirconium"));
    let mut s = Site::new();
    s.stages(1, short - 1);
    assert_eq!(s.split(), (0, 0));
    s.stages(short, short);
    assert_eq!(s.split(), (700, 40));
    s.stages(short + 1, long);
    // 自动选料仍跑粗分，精分要在头槽上手动选。
    s.pin_fine_split();
    let (zr, hf) = s.split();
    assert!(zr >= 900 && hf >= 100, "{zr} {hf}");
}
