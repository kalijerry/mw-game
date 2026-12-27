//! 旧装配卡仍可取出，已受理的订单能续做，新订单和常备库存不能再调用停用的装配卡。

use mw_items::{ItemRegistry, RecipeRegistry};
use mw_save::{SaveError, StateStore};
use mw_vault_host::{written_card, PatternDraft, RackUse, VaultNet, VaultOp};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};
use std::collections::BTreeMap;

const TERM: BlockPos = BlockPos::new(3, 1, 1);
const RACK: BlockPos = BlockPos::new(1, 1, 1);
const BENCH: BlockPos = BlockPos::new(2, 1, 2);

#[derive(Default)]
struct Save(BTreeMap<String, Vec<u8>>);

impl StateStore for Save {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        Ok(self.0.get(domain).cloned())
    }

    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.0.insert(domain.into(), bytes.to_vec());
        Ok(())
    }
}

fn draft(items: &ItemRegistry, rows: &[(usize, &str)]) -> PatternDraft {
    let mut draft = PatternDraft::default();
    for &(i, key) in rows {
        draft.inputs[i] = Some((items.id(key).unwrap().0, 1));
    }
    draft
}

#[test]
fn retired_assembly_is_available_only_to_accepted_orders() {
    let (items, current) = mw_content::default_items().unwrap();
    let id = |key: &str| items.id(key).unwrap();
    let linked = id("pack_linked");
    // 旧版的联线背包，以及一条用它作中间件的测试配方。
    let old = RecipeRegistry::from_json(
        &items,
        r#"{"recipes":[
          {"id":"old_pack","station":"workbench","shape":["CWC","CTC","CCC"],
           "key":{"C":"cloth","W":"wire","T":"chest_t3"},"output":{"item":"pack_linked","count":1}},
          {"id":"needs_pack","station":"workbench","shape":["P"],
           "key":{"P":"pack_linked"},"output":{"item":"stone","count":1}}
        ]}"#,
    )
    .unwrap();
    let mut pack = draft(&items, &[(1, "wire"), (4, "chest_t3")]);
    for slot in &mut pack.inputs {
        slot.get_or_insert((id("cloth").0, 1));
    }
    assert!(written_card(&items, &current, &pack).is_none());
    let pack_card = written_card(&items, &old, &pack).unwrap();
    let uses_pack = draft(&items, &[(0, "pack_linked")]);
    let stick = draft(&items, &[(0, "plank"), (3, "plank")]);
    let cards = [
        pack_card,
        written_card(&items, &old, &uses_pack).unwrap(),
        written_card(&items, &current, &stick).unwrap(),
    ];
    let mut reg = Registry::new();
    mw_vault::register_vault_blocks(&mut reg).unwrap();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    for (at, key) in [
        (RACK, "base:vault_rack"),
        (BlockPos::new(2, 1, 1), "base:vault_line_light"),
        (TERM, "base:vault_term"),
        (BENCH, "base:vault_assembler"),
    ] {
        world.set_block(at, reg.lookup(key).unwrap());
    }
    let events = world.drain_events();
    let mut before = VaultNet::new(&reg);
    before.apply(&world, &events, &events);
    let disk = mw_items::ItemStack::new(id("vault_disk_2"), 1);
    assert_eq!(before.use_rack(RACK, Some(disk), &items), RackUse::Inserted);
    for (i, card) in cards.into_iter().enumerate() {
        assert!(before.card_insert(BENCH, i, card, &items, &world, &reg));
    }
    for (item, qty) in [
        ("cloth", 28),
        ("wire", 4),
        ("chest_t3", 4),
        ("plank", 2),
        ("pack_linked", 1),
    ] {
        let put = VaultOp::Put {
            item: item.into(),
            qty,
            slot: 0,
        };
        assert!(before.apply_op(TERM, &put, &items, None));
    }
    let order = VaultOp::OrderStart {
        item: "pack_linked".into(),
        qty: 1,
    };
    let dependent = id("stone").0;
    let preview = |net: &mut VaultNet, target, n| {
        net.plan_order(TERM, target, n, &items, None).unwrap().ready
    };
    assert!(preview(&mut before, dependent, 2));
    assert!(before.apply_op(TERM, &order, &items, None));
    let mut save = Save::default();
    assert!(before.save_state(&mut save, &items).is_empty());

    let mut net = VaultNet::new(&reg);
    net.suspend_assembly(linked);
    assert!(net.load_state(&mut save, &items).is_empty());
    net.apply(&world, &events, &events);
    assert!(!net.craftables(TERM, &items, None).contains(&linked.0));
    // 旧成品可以用，但缺的第二件不能再调用停用配方补造。
    assert!(preview(&mut net, dependent, 1));
    for (target, n) in [(linked.0, 1), (dependent, 2)] {
        assert!(!preview(&mut net, target, n));
        assert!(!net.start_order(TERM, target, n, &items, None));
    }
    // 上次存档后还接过一单。只有恢复这条已获准日志时才允许用旧卡。
    let logged = VaultOp::decode(&order.encode()).unwrap();
    assert!(!net.apply_op(TERM, &logged, &items, None));
    assert!(net.replay_suspended_order(TERM, &logged, &items, None));
    assert!(!net.apply_op(TERM, &order, &items, None));
    assert!(net.keep_stock(TERM, linked.0, 4));
    assert!(net.start_order(TERM, id("stick").0, 4, &items, None));
    for _ in 0..100 {
        net.tick_orders(None, &world, &items, 100);
    }
    let stock = net.item_stock(TERM, &items).unwrap();
    assert_eq!(stock["pack_linked"], 3); // 已存、在制、日志各一件。
    assert_eq!(stock["stick"], 4);
    assert_eq!(stock["cloth"], 14);
    assert_eq!(stock["wire"], 2);
    assert_eq!(stock["chest_t3"], 2);
    assert_eq!(net.card_eject(BENCH, 0, &items), Some(pack_card));
}
