//! 玩法层存储墙、抽屉柜与缓冲箱接线集成测试：
//! 覆盖容量与档位契约、满格/缺料/非法槽位拒收、远程同步与界面回显一致性及 64 位 `Coord` 远坐标确定性。

use mw_items::{ItemId, ItemRegistry, ItemStack};
use mw_mod_containers::{Chest as WireChest, Containers, CONVERT_FLAG};
use mw_play::{default_blocks, default_items, Chests, PackConfig, VoxelGame};
use mw_stream::StreamConfig;
use mw_world::{coord, BlockPos, BlockRegistry, Chunk, ChunkPos, ChunkSource, Coord, World, AIR};
use std::sync::Arc;

const FAR_X: Coord = coord(1_000_000_003);
const FAR_Z: Coord = coord(-1_000_000_005);

fn far_pos(dx: Coord, y: Coord, dz: Coord) -> BlockPos {
    BlockPos::new(FAR_X + dx, y, FAR_Z + dz)
}
fn st(items: &ItemRegistry, key: &str, count: u32) -> ItemStack {
    ItemStack::new(items.id(key).unwrap(), count)
}
fn pairs(slots: &[Option<ItemStack>]) -> Vec<(ItemId, u32)> {
    slots.iter().flatten().map(|s| (s.item, s.count)).collect()
}
fn encode_box(items: &Arc<ItemRegistry>, pos: BlockPos, chest: WireChest) -> Vec<u8> {
    let mut all = Containers::new(items.clone());
    all.insert([pos.x, pos.y, pos.z], chest);
    all.encode().unwrap()
}

struct Empty;
impl ChunkSource for Empty {
    fn generate(&self, _: ChunkPos) -> Chunk {
        Chunk::default()
    }
}

fn open_remote() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 1,
        ..Default::default()
    };
    let (models, src) = (Default::default(), Arc::new(Empty));
    VoxelGame::open_remote(&models, src, glam::Vec3::ZERO, cfg, PackConfig::default()).unwrap()
}

fn set_remote_chunk(game: &mut VoxelGame, at: BlockPos, blocks: &[(BlockPos, &str)]) {
    let mut chunk = Chunk::default();
    let reg = game.registry();
    for &(pos, name) in blocks {
        chunk.set(pos.local(), reg.lookup(name).unwrap());
    }
    game.apply_remote_chunk(at.chunk(), chunk);
}

#[test]
fn drawer_buffer_and_hub_blocks_wire_capacities_and_reject_bad_ops() {
    let blocks = default_blocks().unwrap();
    let (items, _) = default_items().unwrap();
    let items = Arc::new(items);
    let mut chests = Chests::new(&blocks, items.clone());
    let mut world = World::new();
    let origin = far_pos(0, 2, 0);
    world.insert_chunk(origin.chunk(), Chunk::filled(AIR));
    world.drain_events();

    let specs = [
        ("base:drawer_1", 1, Some(2_048)),
        ("base:drawer_2", 2, Some(1_024)),
        ("base:drawer_4", 4, Some(512)),
        ("base:drawer_slim_2", 2, Some(512)),
        ("base:drawer_slim_4", 4, Some(256)),
        ("base:buffer_chest_t0", 1, None),
        ("base:buffer_chest_t1", 2, None),
        ("base:buffer_chest_t2", 4, None),
        ("base:buffer_chest_t3", 9, None),
        ("base:chest_t1", 36, None),
        ("base:chest_t2", 54, None),
        ("base:chest_t3", 72, None),
        ("base:chest_display", 24, None),
        ("base:chest_blast", 54, None),
    ];
    for (idx, &(name, slots, cap)) in specs.iter().enumerate() {
        let pos = far_pos((idx % 4) as Coord, 2, (idx / 4) as Coord);
        world.set_block(pos, blocks.lookup(name).unwrap());
        let h = chests.chest_at(&world, pos).unwrap();
        let g = h.read().unwrap();
        assert_eq!((g.slots().len(), g.slot_cap()), (slots, cap), "{name}");
    }
    for t in 0..4u8 {
        let id = blocks.lookup(&format!("base:buffer_chest_t{t}")).unwrap();
        assert_eq!(chests.buffer_tier(id), Some(t));
    }
    let (hub, stone_pos, unloaded) = (far_pos(0, 2, 4), far_pos(1, 2, 4), far_pos(64, 2, 64));
    world.set_block(hub, blocks.lookup("base:drawer_hub").unwrap());
    world.set_block(stone_pos, blocks.lookup("base:stone").unwrap());
    world.drain_events();
    assert!(chests.is_hub(&world, hub) && !chests.is_chest(&world, hub));
    for p in [hub, stone_pos, unloaded] {
        assert!(chests.chest_at(&world, p).is_none());
    }

    let (stone, plank) = (st(&items, "stone", 1), st(&items, "plank", 1));
    let drawer2 = chests.chest_at(&world, far_pos(1, 2, 0)).unwrap();
    {
        let mut d = drawer2.write().unwrap();
        // 同种物品只能占一格，满额后 give 拒收且不占用第二格。
        assert_eq!(d.give(stone.with_count(900)), 900);
        assert_eq!(d.give(stone.with_count(200)), 124);
        assert_eq!(d.give(stone.with_count(5)), 0);
        assert_eq!((d.slots()[1], d.fill_level()), (None, (1_024, 2_048)));
        assert_eq!(d.space_for(plank.item.0), 1_024);
        // 缺料/过滤器不匹配拒收，越界与错误长度还原均保持原状态。
        assert_eq!(d.take(10, &|id| id == plank.item.0), None);
        assert_eq!(d.set_slot(2, Some(plank)), Some(plank));
        let over = d.set_slot(0, Some(stone.with_count(1_100)));
        assert_eq!(over, Some(stone.with_count(76)));
        assert!(!d.restore_slots(vec![None; 3]));
        let took = d.take(300, &|id| id == stone.item.0);
        assert_eq!(
            (took, d.count_of(stone.item.0)),
            (Some(stone.with_count(300)), 724)
        );
        assert_eq!(d.set_slot(0, Some(stone.with_count(0))), None);
        assert_eq!(d.total(), 0);
    }
    let buf0 = chests.chest_at(&world, origin.offset([1, 0, 1])).unwrap();
    let mut b = buf0.write().unwrap();
    assert_eq!(
        (b.give(plank.with_count(70)), b.give(plank.with_count(1))),
        (64, 0)
    );
    assert_eq!(
        (b.fill_level(), b.set_slot(1, Some(stone))),
        ((64, 64), Some(stone))
    );
}

#[test]
fn conversion_drawer_window_readout_and_sync_reject_overflow_and_bad_items() {
    let mut game = open_remote();
    let items = game.chests().items().clone();
    let pos = far_pos(0, 2, 0);
    set_remote_chunk(&mut game, pos, &[(pos, "base:drawer_convert")]);
    let raw = WireChest::new(1, items.clone()).with_cap_word(2_304 | CONVERT_FLAG);
    game.install_remote_chest(pos, &encode_box(&items, pos, raw))
        .unwrap();

    let h = game.chest_at(pos).unwrap();
    let (ingot, block) = (
        items.id("iron_ingot").unwrap(),
        items.id("iron_block").unwrap(),
    );
    let dirt = items.id("dirt").unwrap();
    let mut d = h.write().unwrap();
    assert!(d.converting() && d.slot_cap() == Some(2_304));
    assert!(d
        .set_window_slots(&[Some(ItemStack::new(ingot, 95)), None])
        .is_empty());
    assert_eq!(pairs(&d.window_slots()), [(ingot, 95), (block, 10)]);

    // 大件格取走 3 个整块 => 扣减 27 个小件，剩 68 个小件（7 整块）。
    let v = [
        Some(ItemStack::new(ingot, 95)),
        Some(ItemStack::new(block, 7)),
    ];
    assert!(d.set_window_slots(&v).is_empty());
    assert_eq!(pairs(&d.window_slots()), [(ingot, 68), (block, 7)]);

    // 超容小件退回溢出；异种物品写入大件格会先扣掉旧 7 块（63 小件）再退回异种物品。
    let v = [
        Some(ItemStack::new(ingot, 2_310)),
        Some(ItemStack::new(dirt, 2)),
    ];
    assert_eq!(
        d.set_window_slots(&v),
        vec![ItemStack::new(ingot, 6), ItemStack::new(dirt, 2)]
    );
    assert_eq!(
        (d.count_of(ingot.0), d.fill_level()),
        (2_241, (2_241, 2_304))
    );
}

#[test]
fn remote_storage_sync_mirrors_authoritative_state_and_rejects_corrupt_packets() {
    let mut game = open_remote();
    let items = game.chests().items().clone();
    let (buf_pos, conv_pos, stone_pos) = (far_pos(0, 2, 0), far_pos(1, 2, 0), far_pos(2, 2, 0));
    let layout = [
        (buf_pos, "base:buffer_chest_t1"),
        (conv_pos, "base:drawer_convert"),
        (stone_pos, "base:stone"),
    ];
    set_remote_chunk(&mut game, buf_pos, &layout);

    let mut bad_buf = WireChest::new(9, items.clone());
    bad_buf.set_slot(0, Some(st(&items, "coal", 3)));
    let bad = encode_box(&items, buf_pos, bad_buf);
    assert!(game.install_remote_chest(buf_pos, &bad).is_err());
    assert!(game.install_remote_chest(stone_pos, &bad).is_err());
    assert!(game
        .install_remote_chest(buf_pos, &bad[..bad.len() - 1])
        .is_err());
    assert!(game.chest_at(buf_pos).is_none());

    let mut good_buf = WireChest::new(2, items.clone());
    good_buf.set_slot(0, Some(st(&items, "coal", 12)));
    good_buf.set_slot(1, Some(st(&items, "stone", 4)));
    game.install_remote_chest(buf_pos, &encode_box(&items, buf_pos, good_buf))
        .unwrap();
    let opened = game.chest_at(buf_pos).unwrap();
    assert_eq!(opened.read().unwrap().fill_level(), (16, 128));
    assert!(game.install_remote_chest(buf_pos, &bad).is_err());
    assert_eq!(
        (opened.read().unwrap().total(), game.chests().len()),
        (16, 0)
    );

    let (ingot, block) = (
        items.id("iron_ingot").unwrap(),
        items.id("iron_block").unwrap(),
    );
    let mut conv = WireChest::new(1, items.clone()).with_cap_word(4_608 | CONVERT_FLAG);
    conv.set_slot(0, Some(ItemStack::new(ingot, 95)));
    game.install_remote_chest(conv_pos, &encode_box(&items, conv_pos, conv))
        .unwrap();
    let h = game.chest_at(conv_pos).unwrap();
    assert_eq!(
        pairs(&h.read().unwrap().window_slots()),
        [(ingot, 95), (block, 10)]
    );
    assert_eq!(h.read().unwrap().slot_cap(), Some(4_608));

    game.revoke_remote_scene(buf_pos.chunk());
    set_remote_chunk(&mut game, buf_pos, &[(buf_pos, "base:buffer_chest_t1")]);
    assert!(game.chest_at(buf_pos).is_none());
}

#[test]
fn far_coord_break_drops_and_replay_are_deterministic() {
    let blocks = default_blocks().unwrap();
    let (items, _) = default_items().unwrap();
    let items = Arc::new(items);
    let (stone, coal) = (st(&items, "stone", 1), st(&items, "coal", 1));
    let run = |base: BlockPos| {
        let mut world = World::new();
        world.insert_chunk(base.chunk(), Chunk::filled(AIR));
        let buf = base.offset([1, 0, 0]);
        world.set_block(base, blocks.lookup("base:drawer_2").unwrap());
        world.set_block(buf, blocks.lookup("base:buffer_chest_t2").unwrap());
        world.drain_events();
        let mut chests = Chests::new(&blocks, items.clone());
        let d = chests.chest_at(&world, base).unwrap();
        let b = chests.chest_at(&world, buf).unwrap();
        {
            let mut dg = d.write().unwrap();
            assert_eq!(dg.give(stone.with_count(300)), 300);
            assert_eq!(dg.give(coal.with_count(40)), 40);
            assert_eq!(
                dg.take(50, &|id| id == stone.item.0),
                Some(stone.with_count(50))
            );
        }
        assert_eq!(b.write().unwrap().give(coal.with_count(100)), 100);
        let fill = (
            d.read().unwrap().fill_level(),
            b.read().unwrap().fill_level(),
        );
        let snap = (fill, d.read().unwrap().space_for(stone.item.0));
        world.set_block(base, AIR);
        world.set_block(buf, AIR);
        let events = world.drain_events();
        let drops = chests.on_events(&world, &events);
        assert!(chests.on_events(&world, &events).is_empty() && chests.is_empty());
        let mut out: Vec<_> = drops.into_iter().flat_map(|x| x.items).collect();
        out.sort();
        (snap, out)
    };
    let (snap_a, drops_a) = run(BlockPos::new(FAR_X, 2, FAR_Z));
    let (snap_b, drops_b) = run(BlockPos::new(-FAR_X, 2, -FAR_Z));
    assert_eq!((snap_a, &drops_a), (snap_b, &drops_b));
    assert_eq!(snap_a, (((290, 2_048), (100, 256)), 774));
    let mut want = vec![
        (stone.item.0, 250),
        (coal.item.0, 36),
        (coal.item.0, 40),
        (coal.item.0, 64),
    ];
    want.sort();
    assert_eq!(drops_a, want);
}
