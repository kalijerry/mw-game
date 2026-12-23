//! 订单测试的场地：一条能写卡、下单、走拍子、存读档的库网线。

use super::super::*;
use crate::authority::terrain::TerrainSnapshot;
use mw_items::ItemRegistry;
use mw_mod_containers::Containers;
use mw_vault_host::RemoteOrder;
use mw_world::Chunk;
use std::collections::BTreeMap;

pub(super) const RACK: [Coord; 3] = [0, 1, 1];
pub(super) const ORDERS: [Coord; 3] = [3, 1, 1];
pub(super) const ASSEMBLER: [Coord; 3] = [1, 1, 2];
pub(super) const PORT: [Coord; 3] = [2, 1, 2];
pub(super) const MACHINE: [Coord; 3] = [2, 1, 3];
pub(super) const GENERATOR: [Coord; 3] = [4, 1, 3];
pub(super) const CABLE: [Coord; 3] = [3, 1, 3];

/// 盘架、线缆、终端一排；装配台和供料口挂在线缆旁，供料口挨着粉碎机，粉碎机经电缆接发电机。
pub(super) struct Line {
    pub(super) host: FactoryHost,
    pub(super) items: Arc<ItemRegistry>,
    reg: Registry,
    plan: PackPlan,
    pub(super) store: DirStore,
    chunk: Chunk,
    rev: u64,
    chests: Containers,
    now: u64,
    _dir: tempfile::TempDir,
}

pub(super) fn at(p: [Coord; 3]) -> BlockPos {
    BlockPos::new(p[0], p[1], p[2])
}

impl Line {
    /// 建好一条线。`card` 是放进装配台（`false`）或供料口（`true`）的工艺卡草稿。
    pub(super) fn new(draft: impl Fn(&ItemRegistry) -> PatternDraft) -> Self {
        let plan = plan();
        let packs = mw_packs::builtin();
        let mut reg = Registry::new();
        for stage in [
            mw_packs::BlockStage::Foundation,
            mw_packs::BlockStage::Structures,
            mw_packs::BlockStage::Tail,
        ] {
            packs.register_blocks_at(&plan, stage, &mut reg).unwrap();
        }
        let (items, recipes) = pack_wire::build(&plan).unwrap();
        let items = Arc::new(items);
        let dir = tempfile::tempdir().unwrap();
        let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(mw_world::AIR));
        let mut chunk = Chunk::filled(mw_world::AIR);
        for (p, name) in [
            (RACK, "base:vault_rack"),
            ([1, 1, 1], "base:vault_line_light"),
            ([2, 1, 1], "base:vault_line_light"),
            (ORDERS, "base:vault_term"),
            (ASSEMBLER, "base:vault_assembler"),
            (PORT, "base:vault_port_feed"),
            (MACHINE, "base:crusher"),
            (CABLE, "base:cable"),
        ] {
            let id = reg.lookup(name).unwrap();
            world.set_block(at(p), id);
            chunk.set(at(p).local(), id);
        }
        let mut before = VaultNet::new(&reg);
        let events = world.drain_events();
        before.apply(&world, &events, &events);
        let disk = mw_vault_host::disk_for("vault_disk_2").unwrap();
        let disk = disk_stack(&items, &disk).unwrap();
        before.use_rack(at(RACK), Some(disk), &items);
        let draft = draft(&items);
        let card = written_card(&items, &recipes, &draft).expect("能写成卡");
        let provider = if draft.processing { PORT } else { ASSEMBLER };
        assert!(before.card_insert(at(provider), 0, card, &items, &world, &reg));
        assert!(before.save_state(&mut store, &items).is_empty());
        let host = FactoryHost::for_plan(&plan, &reg, (1, 0), &mut store)
            .unwrap()
            .expect("factory");
        let chests = Containers::new(items.clone());
        let mut line = Self {
            host,
            items,
            reg,
            plan,
            store,
            chunk,
            rev: 1,
            chests,
            now: 0,
            _dir: dir,
        };
        line.run(5);
        line
    }

    /// 走 `beats` 个 100 毫秒。
    pub(super) fn run(&mut self, beats: usize) {
        let snap = TerrainSnapshot {
            log: Default::default(),
            placements: 0,
            chunks: [(ChunkPos::new(0, 0, 0), self.chunk.clone())].into(),
        };
        let revs: BTreeMap<_, _> = [([0, 0, 0], self.rev)].into();
        for _ in 0..beats {
            self.now += 100;
            self.host
                .step_chests(&snap, &revs, self.now, &mut self.chests)
                .unwrap();
        }
    }

    pub(super) fn set(&mut self, p: [Coord; 3], name: &str) {
        let id = self.reg.lookup(name).unwrap();
        self.chunk.set(at(p).local(), id);
        self.rev += 1;
        self.run(2);
    }

    /// 关掉再开：库网和工厂从存档读回。
    pub(super) fn reopen(&mut self) {
        self.host.save(&mut self.store).unwrap();
        self.host = FactoryHost::for_plan(&self.plan, &self.reg, (1, 0), &mut self.store)
            .unwrap()
            .expect("factory");
        self.now = 0;
        self.run(5);
    }

    pub(super) fn id(&self, key: &str) -> u32 {
        self.items.id(key).expect(key).0
    }

    /// 往网络里放货（只动盘这一侧，不经背包）。
    pub(super) fn put(&mut self, item: &str, qty: u32) {
        let item = item.into();
        assert!(self.op(VaultOp::Put { slot: 0, item, qty }));
    }

    pub(super) fn view(&mut self, plan: Option<PlanAsk>) -> TerminalView {
        self.host.vault_view(ORDERS, plan).expect("terminal online")
    }

    pub(super) fn stored(&mut self, key: &str) -> u64 {
        let lines = self.view(None).lines;
        lines.iter().filter(|l| l.key == key).map(|l| l.count).sum()
    }

    pub(super) fn orders(&mut self) -> Vec<RemoteOrder> {
        self.view(None).orders
    }

    pub(super) fn op(&mut self, op: VaultOp) -> bool {
        self.host.vault_apply(ORDERS, &op)
    }

    pub(super) fn start(&mut self, item: &str, qty: u64) -> bool {
        let item = item.into();
        self.op(VaultOp::OrderStart { item, qty })
    }

    pub(super) fn cancel(&mut self, id: u64) {
        self.op(VaultOp::OrderCancel { id });
    }
}
