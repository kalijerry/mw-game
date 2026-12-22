//! 贴在机器和箱子上的信号件、开关件接信号电路。预期手算：强度 = 现量 × 15 ÷ 容量向下取整。

use mw_circuit::{Cell, Gate, Look, Piece, Site, Switch, LINK_MS};
use mw_factory_host::FactoryState;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_machine::{Block, MachineView, Status};
use mw_mod_factory::{cover_item, CoverWant};
use mw_mod_logistics::site::Containers;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const GENERATOR: BlockPos = BlockPos::new(2, 4, 8);
const CABLE: BlockPos = BlockPos::new(3, 4, 8);
const CRUSHER: BlockPos = BlockPos::new(4, 4, 8);
const CHEST: BlockPos = BlockPos::new(5, 4, 8);
const TOP: u8 = 2;
/// 连到粉碎机顶面的线，另一头是拉杆。
const LEVER: Cell = [4, 5, 11];
/// 箱子顶上的灯，隔着一格蓝线。
const LAMP: Cell = [5, 6, 8];

struct Rig {
    world: World,
    factory: FactoryState,
    chests: Containers,
    circuit: Site,
    now: u64,
    /// 先推进工厂还是先推进电路，不该影响结果。
    factory_first: bool,
}

impl Rig {
    fn open() -> Self {
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        let (items, recipes) = mw_content::default_items().unwrap();
        let (factory, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.drain_events();
        for (p, name) in [
            (GENERATOR, "generator"),
            (CABLE, "cable"),
            (CRUSHER, "crusher"),
            (CHEST, "chest"),
        ] {
            world.set_block(p, reg.lookup(&format!("base:{name}")).unwrap());
        }
        let mut rig = Self {
            world,
            factory,
            chests: Containers::new(&reg, 64),
            circuit: Site::new(),
            now: 0,
            factory_first: false,
        };
        rig.feed();
        rig.factory.join_circuit(&mut rig.circuit, 0);
        rig.circuit.advance(0, &[]);
        assert_eq!(rig.factory.industry.add_fuel(GENERATOR, "coal", 64), 64);
        rig.insert(CRUSHER, 64);
        rig
    }

    fn ore(&self) -> u32 {
        self.factory.industry.items().id("copper_ore").unwrap().0
    }

    fn insert(&mut self, machine: BlockPos, n: u32) {
        let ore = self.ore();
        let ind = &mut self.factory.industry;
        ind.with_machine(machine, |m| m.input.insert(ore, n))
            .unwrap();
    }

    fn fill_chest(&mut self, count: u32) {
        let item = self.ore();
        let chest = self.chests.chest_at(&self.world, CHEST).unwrap();
        assert_eq!(chest.write().unwrap().give(Stack { item, count }), count);
    }

    fn feed(&mut self) {
        let events = self.world.drain_events();
        self.factory
            .on_events(&self.world, &events, &mut self.chests);
    }

    fn cover(&mut self, at: BlockPos, face: u8, want: Option<CoverWant<'_>>) {
        let spec = cover_item(face, want.as_ref());
        self.factory.industry.configure(at, &spec).unwrap();
        self.feed();
        // 当场登记，与之后每步推进多长无关。
        self.factory.take_circuit_links().apply(&mut self.circuit);
    }

    fn part(&mut self, cell: Cell, piece: Piece) {
        self.circuit.edit(cell, Some(piece));
    }

    fn step(&mut self, dt: u64) {
        self.now += dt;
        if self.factory_first {
            self.run_factory(dt);
        }
        let out = self.circuit.advance(self.now, &[]);
        self.factory.feed_circuit(&out.ports);
        for (cell, piece) in out.writes {
            self.circuit.edit(cell, Some(piece));
        }
        if !self.factory_first {
            self.run_factory(dt);
        }
    }

    fn run_factory(&mut self, dt: u64) {
        self.factory.advance(dt).unwrap();
        self.feed();
        self.factory.take_circuit_links().apply(&mut self.circuit);
    }

    fn run(&mut self, step: u64, total: u64) {
        let end = self.now + total;
        while self.now < end {
            self.step(step.min(end - self.now));
        }
    }

    fn status(&self) -> Status {
        let ind = &self.factory.industry;
        ind.read_machine(CRUSHER, |m| m.status()).unwrap()
    }

    fn stopped(&self) -> bool {
        self.status() == Status::Idle(Block::Switched)
    }

    fn work(&mut self) -> (u32, Vec<u64>) {
        let dust = self.factory.industry.items().id("copper_dust").unwrap().0;
        let ind = &mut self.factory.industry;
        ind.with_machine(CRUSHER, |m| {
            let left = m.batches().iter().map(|b| b.progress_ms).collect();
            (m.output.count(dust), left)
        })
        .unwrap()
    }

    fn lever_line(&mut self) {
        for z in 8..11 {
            self.part([4, 5, z], Piece::Wire(0));
        }
        self.lever(false);
    }

    fn lever(&mut self, on: bool) {
        self.part(LEVER, Piece::Switch(Switch::Lever, on));
    }

    fn lamp_line(&mut self) {
        self.part([5, 5, 8], Piece::Wire(1));
        self.part(LAMP, Piece::Lamp(Look::Off));
    }
}

#[test]
fn a_lever_on_a_wire_runs_and_stops_the_machine() {
    let mut r = Rig::open();
    r.lever_line();
    r.cover(CRUSHER, TOP, Some(CoverWant::Switch(1)));
    r.run(50, 1_000);
    assert!(r.stopped());
    r.lever(true);
    r.run(50, 1_000);
    assert!(!r.stopped());
    // 同格的信号件管不着接了线的开关件。
    r.cover(CRUSHER, 3, Some(CoverWant::Signal("working")));
    r.lever(false);
    r.run(50, 1_000);
    assert_eq!(r.factory.industry.signal_at(CRUSHER), 0);
    assert!(r.stopped());
    // 剪断最后一格线，开关件回头看同格的信号件（现在是 0），仍然停着；取下就转。
    r.circuit.edit([4, 5, 8], None);
    r.run(50, 1_000);
    assert!(r.stopped());
    r.cover(CRUSHER, TOP, None);
    r.run(50, 1_000);
    assert!(!r.stopped());
}

#[test]
fn a_reset_switch_cover_hears_the_wire_again() {
    let mut r = Rig::open();
    r.lever_line();
    r.lever(true);
    r.cover(CRUSHER, TOP, Some(CoverWant::Switch(1)));
    r.run(50, 1_000);
    assert!(!r.stopped());
    // 两拍之间取下又贴回，或只改阈值，电路那边没有任何变化。
    r.cover(CRUSHER, TOP, None);
    r.cover(CRUSHER, TOP, Some(CoverWant::Switch(15)));
    r.run(50, 1_000);
    assert!(!r.stopped());
    r.cover(CRUSHER, TOP, Some(CoverWant::Switch(8)));
    r.run(50, 1_000);
    assert!(!r.stopped());
}

#[test]
fn a_chest_signal_reaches_the_wire_on_its_own_face_only() {
    let mut r = Rig::open();
    r.lamp_line();
    r.fill_chest(864);
    r.cover(CHEST, 3, Some(CoverWant::Signal("stock")));
    r.run(50, 1_000);
    assert_eq!(r.circuit.level([5, 5, 8]), 0, "贴在底面，不从顶面出去");
    r.cover(CHEST, 3, None);
    r.cover(CHEST, TOP, Some(CoverWant::Signal("stock")));
    r.run(50, 1_000);
    // 864 × 15 ÷ 1728 = 7.5。
    assert_eq!(r.circuit.level([5, 5, 8]), 7);
    assert_eq!(r.circuit.level(LAMP), 7);
    r.cover(CHEST, TOP, None);
    r.run(50, 1_000);
    assert_eq!(r.circuit.level([5, 5, 8]), 0);
    assert!(r.circuit.port_cells().is_empty());
}

/// 自振电路按 0.9 秒一周期开关粉碎机，粉碎机的运转信号再点灯。
fn clockwork(step: u64, factory_first: bool) -> (Vec<u8>, (u32, Vec<u64>), u8) {
    let mut r = Rig::open();
    r.factory_first = factory_first;
    let gate = |g, front| Piece::Gate(g, Look::Off, front);
    r.part([3, 5, 11], gate(Gate::Inverter, 3));
    r.part([3, 5, 13], gate(Gate::Delay(8), 1));
    for z in 11..=13 {
        r.part([2, 5, z], Piece::Wire(0));
    }
    for z in 8..=13 {
        r.part([4, 5, z], Piece::Wire(0));
    }
    r.cover(CRUSHER, TOP, Some(CoverWant::Switch(1)));
    r.cover(CRUSHER, 3, Some(CoverWant::Signal("working")));
    r.part([4, 3, 8], Piece::Wire(2));
    r.part([4, 2, 8], Piece::Lamp(Look::Off));
    r.run(step, 20_000);
    let work = r.work();
    let level = r.factory.industry.signal_at(CRUSHER);
    (r.circuit.save().unwrap(), work, level)
}

#[test]
fn the_result_does_not_depend_on_step_length_or_who_goes_first() {
    let want = clockwork(50, false);
    // 一直接通和一直断开都不会得到这个产量。
    assert!(want.1 .0 > 0, "{want:?}");
    for step in [10, 50, LINK_MS] {
        for factory_first in [false, true] {
            let got = clockwork(step, factory_first);
            assert_eq!(got, want, "步长 {step}，先工厂 {factory_first}");
        }
    }
}

#[test]
fn rejoining_after_a_reload_keeps_the_machine_as_it_was() {
    let mut r = Rig::open();
    r.lever_line();
    r.lever(true);
    r.lamp_line();
    r.fill_chest(864);
    r.cover(CRUSHER, TOP, Some(CoverWant::Switch(1)));
    r.cover(CHEST, TOP, Some(CoverWant::Signal("stock")));
    r.run(50, 1_000);
    let bytes = r.circuit.save().unwrap();
    r.circuit = Site::load(&bytes).unwrap();
    // 存档里多出一个端口：那一格的面件已经没了。
    r.circuit.set_port([9, 9, 9], 1, 0);
    r.factory.join_circuit(&mut r.circuit, r.now);
    for _ in 0..20 {
        r.step(50);
        assert!(!r.stopped());
        assert_eq!(r.circuit.level(LAMP), 7);
    }
    assert_eq!(r.circuit.port_cells(), [[4, 4, 8], [5, 4, 8]]);
}
