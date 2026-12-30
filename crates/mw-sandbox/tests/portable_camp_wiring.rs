//! 便携储物（收纳袋/折叠箱/绑定箱）与露营（篝火直烤/炊烟/草席/坐垫）跨模块联动集成测试。

use mw_items::{
    BoundChest, ItemId, ItemStack, PortableBoxPayload, PortableBoxSlot, StorageError,
    BUNDLE_MAX_WEIGHT, PORTABLE_BOX_SLOTS,
};
use mw_sandbox::{
    bed::{is_any_bed, is_straw_bed, is_villager_claimable_bed, STRAW_BED},
    campfire::{
        is_any_campfire, is_campfire, is_unlit_campfire, survey, CAMPFIRE, CAMPFIRE_UNLIT, FLAMES,
        SURVEY_DEPTH, SURVEY_RADIUS,
    },
    campfire_cook::{
        smoke_height, toggle_action, CampfireCook, CampfireToggle, CAMPFIRE_COOK_MS,
        CAMPFIRE_COOK_SLOTS, SMOKE_HEIGHT_NORMAL, SMOKE_HEIGHT_SIGNAL,
    },
    camping::{cushion_seat_pos, HAY_BALE},
    mapping::{block_for_item, drop_for_block, item_for_block},
    storage_blocks::BOUND_CHEST,
};
use mw_world::{BlockAccess, BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Coord, Registry};

fn build_camp_world() -> (Registry, mw_world::World) {
    let mut reg = Registry::new();
    mw_sandbox::blocks::register_basic_blocks(&mut reg).unwrap();
    mw_sandbox::bed::register_bed_block(&mut reg).unwrap();
    mw_sandbox::campfire::register_campfire_blocks(&mut reg).unwrap();
    mw_sandbox::utility_blocks::register_utility_blocks(&mut reg).unwrap();
    mw_sandbox::camping::register_camping_tail(&mut reg).unwrap();
    mw_sandbox::storage_blocks::register_storage_blocks(&mut reg).unwrap();
    for (i, name) in FLAMES
        .iter()
        .map(|f| f.ore_block)
        .chain(["base:dirt"])
        .enumerate()
    {
        if reg.lookup(name).is_none() {
            reg.register(BlockDef::solid(name, 1_000 + i as u32))
                .unwrap();
        }
    }
    (reg, mw_world::World::new())
}

fn place_ore_cluster(world: &mut mw_world::World, reg: &Registry, center: BlockPos) {
    let base = center.chunk();
    for (dy, dz, dx) in
        (-3..=1).flat_map(|dy| (-1..=1).flat_map(move |dz| (-1..=1).map(move |dx| (dy, dz, dx))))
    {
        let pos = ChunkPos::new(base.x + dx, base.y + dy, base.z + dz);
        if world.chunk(pos).is_none() {
            world.insert_chunk(pos, Chunk::default());
        }
    }
    for (off, name) in [
        ([2, -8, 1], "base:ore_copper"),
        ([-3, -12, -2], "base:ore_tin"),
        ([-3, -13, -2], "base:ore_tin"),
        ([SURVEY_RADIUS, -SURVEY_DEPTH, 0], "base:ore_zinc"),
    ] {
        world.set_block(center.offset(off), reg.lookup(name).unwrap());
    }
}

#[test]
fn bundle_portable_box_campfire_and_straw_bed_wiring() {
    let (items, _) = mw_sandbox::builtin().unwrap();
    let (reg, _) = build_camp_world();

    let id = |k| items.id(k).unwrap();
    let mut bundle = ItemStack::new(id("bundle_blue"), 1);
    for key in ["raw_fish", "straw_bed"] {
        let (next, rest) = items
            .bundle_insert(bundle, ItemStack::new(id(key), 1))
            .unwrap();
        assert!(rest.is_none());
        bundle = next;
    }
    let starter = ItemStack::new(id("fire_starter"), 1);
    let (bundle, starter_rest) = items.bundle_insert(bundle, starter).unwrap();
    assert_eq!(starter_rest, Some(starter));
    let inner_before = items.bundle_contents(bundle).unwrap().unwrap();
    assert_eq!(inner_before.entries().len(), 2);

    // 便携折叠箱允许并存已打包的收纳袋与不可堆叠露营工具，载荷往返完整保留。
    let mut slots = vec![None; PORTABLE_BOX_SLOTS];
    (slots[0], slots[1]) = (Some(bundle), Some(starter));
    let payload = PortableBoxPayload::from_slots(&items, &slots)
        .unwrap()
        .unwrap();
    let box_stack = items
        .with_portable_box_contents(ItemStack::new(id("portable_box_green"), 1), Some(&payload))
        .unwrap();
    let sum = items.portable_box_summary(box_stack).unwrap();
    assert_eq!((sum.filled_slots, sum.total_slots), (2, 27));

    let unpacked = items
        .portable_box_contents(box_stack)
        .unwrap()
        .unwrap()
        .into_slots(&items)
        .unwrap();
    assert_eq!(unpacked[1], Some(starter));
    assert_eq!(
        toggle_action(false, "fire_starter"),
        Some(CampfireToggle::Relight)
    );
    let mut inner_after = items
        .bundle_contents(unpacked[0].unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(inner_after, inner_before);

    // 取出草席床校验规则、生鱼投入篝火直烤（分步推进与单步推进一致）。
    let mut raw_keys = Vec::new();
    for _ in 0..2 {
        let popped = inner_after.take_selected(&items).unwrap();
        let key = items.get(popped.item).key.clone();
        if key == "straw_bed" {
            assert!(is_straw_bed(STRAW_BED) && is_any_bed(STRAW_BED));
            assert!(!is_villager_claimable_bed(STRAW_BED));
        } else {
            raw_keys.push(key);
        }
    }
    assert!(inner_after.is_empty());
    assert_eq!(raw_keys, ["raw_fish"]);

    let [mut cook_split, mut cook_single, mut cook_break] =
        std::array::from_fn(|_| CampfireCook::default());
    for key in &raw_keys {
        assert!(cook_split.push(key) && cook_single.push(key) && cook_break.push(key));
    }
    let mut split_out = Vec::new();
    for _ in 0..3 {
        split_out.extend(cook_split.advance(CAMPFIRE_COOK_MS / 3));
    }
    assert_eq!(split_out, cook_single.advance(CAMPFIRE_COOK_MS));
    assert_eq!(split_out, ["cooked_fish"]);
    assert_eq!(cook_break.take_all(), raw_keys);
    assert!(cook_break.is_empty());

    // 熟食回装收纳袋，个人绑定箱独立校验通过。
    let mut cooked_bundle = ItemStack::new(id("bundle_blue"), 1);
    for out_key in &split_out {
        let (next, rest) = items
            .bundle_insert(cooked_bundle, ItemStack::new(items.id(out_key).unwrap(), 1))
            .unwrap();
        assert!(rest.is_none());
        cooked_bundle = next;
    }
    assert_eq!(
        items.bundle_summary(cooked_bundle).unwrap().entries.len(),
        1
    );
    let mut bound = BoundChest::new();
    *bound.inventory_mut().slot_mut(0) = Some(ItemStack::new(items.id("campfire").unwrap(), 1));
    bound.validate(&items).unwrap();

    // 燃/熄切换与方块-物品双向映射一致性。
    assert!(is_campfire(CAMPFIRE) && !is_unlit_campfire(CAMPFIRE));
    assert!(is_unlit_campfire(CAMPFIRE_UNLIT) && is_any_campfire(CAMPFIRE_UNLIT));
    let water = CampfireToggle::Extinguish { wear_tool: false };
    let shovel = CampfireToggle::Extinguish { wear_tool: true };
    assert_eq!(toggle_action(true, "bucket_water"), Some(water));
    assert_eq!(toggle_action(true, "iron_shovel"), Some(shovel));
    assert_eq!(
        drop_for_block(&items, CAMPFIRE_UNLIT).as_deref(),
        Some("campfire")
    );
    assert_eq!(
        block_for_item(&reg, "portable_box_green").as_deref(),
        Some("base:portable_box_green")
    );
    assert_eq!(
        item_for_block(&items, BOUND_CHEST).as_deref(),
        Some("bound_chest")
    );
}

#[test]
fn storage_and_campfire_reject_nesting_overflow_and_invalid_inputs() {
    let (items, _) = mw_sandbox::builtin().unwrap();
    let bundle_id = items.id("bundle").unwrap();
    let stick_id = items.id("stick").unwrap();
    let stone_id = items.id("stone").unwrap();

    let (empty, st) = (ItemStack::new(bundle_id, 1), ItemStack::new);
    let ins = |a, b| items.bundle_insert(a, b);
    for forbidden in ["bundle", "bundle_red", "portable_box", "portable_box_cyan"] {
        let fid = items.id(forbidden).unwrap();
        assert_eq!(
            ins(empty, st(fid, 1)),
            Err(StorageError::NestingForbidden),
            "{forbidden}"
        );
    }
    assert_eq!(ins(empty, st(stick_id, 0)), Err(StorageError::InvalidCount));
    assert_eq!(
        ins(st(bundle_id, 2), st(stick_id, 1)),
        Err(StorageError::InvalidCount)
    );
    assert_eq!(
        ins(st(stick_id, 1), st(stone_id, 1)),
        Err(StorageError::InvalidKey)
    );

    // 收纳袋容量守恒：先装 60 木棍，再装 10 只收 4 并退回 6。
    let (b1, rest1) = ins(empty, st(stick_id, 60)).unwrap();
    let (b2, rest2) = ins(b1, st(stick_id, 10)).unwrap();
    assert_eq!((rest1, rest2), (None, Some(st(stick_id, 6))));
    assert_eq!(
        items.bundle_summary(b2).unwrap().used_weight,
        BUNDLE_MAX_WEIGHT
    );

    // 便携折叠箱边界拒绝：越界、零数量、套娃、重复槽位、非箱载体与损坏字节。
    assert_eq!(
        PortableBoxPayload::from_slots(&items, &vec![None; PORTABLE_BOX_SLOTS + 1]),
        Err(StorageError::SlotOutOfRange)
    );
    let red_box = items.id("portable_box_red").unwrap();
    for (bad, err) in [
        (ItemStack::new(stone_id, 0), StorageError::InvalidCount),
        (ItemStack::new(red_box, 1), StorageError::NestingForbidden),
    ] {
        let mut s = vec![None; PORTABLE_BOX_SLOTS];
        s[0] = Some(bad);
        assert_eq!(PortableBoxPayload::from_slots(&items, &s), Err(err));
    }
    let mk = |slot, key: &str| PortableBoxSlot {
        slot,
        key: key.to_owned(),
        count: 1,
        data: Default::default(),
    };
    let dup = PortableBoxPayload {
        slots: vec![mk(3, "stone"), mk(3, "stick")],
    };
    assert_eq!(dup.into_slots(&items), Err(StorageError::DuplicateSlot));
    assert_eq!(
        items.with_portable_box_contents(ItemStack::new(stick_id, 1), None),
        Err(StorageError::InvalidKey)
    );
    assert!(PortableBoxPayload::decode(&[1, 0, 0]).is_err());

    // 绑定箱校验拒绝与篝火解码边界拒绝。
    let mut bad_bound = BoundChest::new();
    for bad in [
        ItemStack::new(ItemId(999_999), 1),
        ItemStack::new(stone_id, 0),
        ItemStack::new(stone_id, items.get(stone_id).max_stack + 1),
    ] {
        *bad_bound.inventory_mut().slot_mut(0) = Some(bad);
        assert!(bad_bound.validate(&items).is_err());
    }
    assert!(CampfireCook::decode_from(&mut [CAMPFIRE_COOK_SLOTS as u8 + 1].as_slice()).is_err());
    assert!(CampfireCook::decode_from(&mut [].as_slice()).is_err());
}

#[test]
fn large_and_negative_coord_determinism_for_campfire_and_cushion() {
    let (reg, mut world) = build_camp_world();
    let hay_id = reg.lookup(HAY_BALE).unwrap();
    let dirt_id = reg.lookup("base:dirt").unwrap();
    let far_pos_x: Coord = (1_i64 << 33) + 123;
    let far_neg_z: Coord = -(1_i64 << 34) - 456;

    for at in [
        BlockPos::new(0, 64, 0),
        BlockPos::new(far_pos_x, 128, far_neg_z),
        BlockPos::new(-far_pos_x, -64, -far_neg_z),
    ] {
        place_ore_cluster(&mut world, &reg, at);
        let found: Vec<_> = survey(&world, &reg, at).iter().map(|f| f.fire).collect();
        assert_eq!(
            found,
            [
                "base:campfire_tin",
                "base:campfire_copper",
                "base:campfire_zinc"
            ]
        );
        let below = at.offset([0, -1, 0]);
        world.set_block(below, hay_id);
        let hay_name = &reg.def(world.block(below).unwrap()).unwrap().name;
        assert_eq!(smoke_height(hay_name), SMOKE_HEIGHT_SIGNAL);
        world.set_block(below, dirt_id);
        let dirt_name = &reg.def(world.block(below).unwrap()).unwrap().name;
        assert_eq!(smoke_height(dirt_name), SMOKE_HEIGHT_NORMAL);

        let seat = cushion_seat_pos([at.x, at.y, at.z]);
        assert_eq!(
            seat,
            [at.x as f64 + 0.5, at.y as f64 + 0.2, at.z as f64 + 0.5]
        );
    }
}
