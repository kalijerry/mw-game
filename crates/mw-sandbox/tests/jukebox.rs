//! 唱片机与 15 张原创可收集音乐唱片的纯底座登记、配方、映射与来源验证。

use mw_items::{Catalog, ItemRegistry};
use mw_sandbox::blocks::register_basic_blocks;
use mw_sandbox::jukebox::{register_jukebox_block, JUKEBOX_BLOCK};
use mw_sandbox::mapping::{block_for_item, drop_for_block};
use mw_world::{BlockDef, BlockId, BlockRegistry, Registry};

const DISC_KEYS: [&str; 15] = [
    "music_disc_hearth",
    "music_disc_moss",
    "music_disc_glacier",
    "music_disc_aurora",
    "music_disc_stone",
    "music_disc_archive",
    "music_disc_anvil",
    "music_disc_chamber",
    "music_disc_sulfur",
    "music_disc_cinder",
    "music_disc_prism",
    "music_disc_rime",
    "music_disc_tide",
    "music_disc_warden",
    "music_disc_crown",
];

#[test]
fn jukebox_block_appends_without_shifting_existing_ids_and_is_idempotent() {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let basic = register_basic_blocks(&mut reg).unwrap();
    let before = reg.len();

    let id = register_jukebox_block(&mut reg).unwrap();
    assert_eq!(id, BlockId(before as u32));
    assert_eq!(reg.lookup(JUKEBOX_BLOCK), Some(id));
    assert_eq!(register_jukebox_block(&mut reg).unwrap(), id);
    assert_eq!(reg.lookup("base:chest"), Some(basic[10]));

    let def = reg.def(id).unwrap();
    assert!(def.solid && def.opaque && def.usable);
    assert_eq!(
        block_for_item(&reg, "jukebox").as_deref(),
        Some(JUKEBOX_BLOCK)
    );
}

#[test]
fn jukebox_and_discs_load_in_pure_base_and_tail_mode() {
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    check_items(&items);
    let jukebox_id = items.id("jukebox").unwrap();
    assert_eq!(recipes.makers(jukebox_id).len(), 1);
    assert_eq!(
        drop_for_block(&items, JUKEBOX_BLOCK).as_deref(),
        Some("jukebox")
    );

    // 模拟启用可选包：jukebox 主题在 append_tool_tail 追加，幂等且不挪动已有物品编号。
    let mut catalog = Catalog::default();
    mw_sandbox::append_items(&mut catalog).unwrap();
    let base_only_len = {
        let mut probe = Catalog::default();
        mw_sandbox::append_items(&mut probe).unwrap();
        probe.build().unwrap().0.len()
    };
    mw_sandbox::append_tool_tail(&mut catalog).unwrap();
    mw_sandbox::append_tool_tail(&mut catalog).unwrap();
    let (tail, _) = catalog.build().unwrap();
    assert!(tail.id("jukebox").unwrap().0 as usize >= base_only_len);
    check_items(&tail);
}

fn check_items(items: &ItemRegistry) {
    assert_eq!(items.max_stack(items.id("jukebox").unwrap()), 64);
    for key in DISC_KEYS {
        let id = items.id(key).unwrap_or_else(|| panic!("missing {key}"));
        assert_eq!(items.max_stack(id), 1, "{key} must not stack");
    }
}
