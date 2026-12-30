//! 模组层便携箱、换算抽屉、锁与熔炉联动：编解码拒收、步长无关确定性与远坐标隔离。

use mw_items::{ItemRegistry, ItemStack, RecipeRegistry, PORTABLE_BOX_SLOTS};
use mw_mod_containers::portable::{comparator_level, pack_box_item, unpack_box_item};
use mw_mod_containers::{
    cap_of_word, commit, cycle_rank, deepen, drawer_spec, large_room, lock_slots, pairs,
    rank_of_word, route_slot, shown, shown_cap, step_furnace, Access, Burn, Chest, Containers,
    ContainersDomain, ContainersStage, Dir, Intent, Locks, Seen, Write, CONVERT_FLAG,
    FURNACE_FUEL_SLOT, FURNACE_OUTPUT_SLOT, FURNACE_SLOTS, MAX_SLOTS, PORTABLE_FLAG,
};
use mw_runtime::action::{Domain, Reject, ResKey, Stage};
use mw_runtime::{from_i64, put3, shift, Coord};
use std::sync::Arc;

fn registry() -> Arc<ItemRegistry> {
    Arc::new(
        ItemRegistry::from_json(
            r#"{"items":[
                {"key":"ore","name":"原矿","category":"material","max_stack":64},
                {"key":"ingot","name":"金属锭","category":"material","max_stack":64},
                {"key":"block","name":"金属块","category":"material","max_stack":64},
                {"key":"coal","name":"煤炭","category":"material","max_stack":64},
                {"key":"stone","name":"石料","category":"block","max_stack":64},
                {"key":"portable_box","name":"便携折叠储物箱","category":"block","max_stack":1},
                {"key":"portable_box_red","name":"红色便携折叠储物箱","category":"block","max_stack":1}
            ]}"#,
        )
        .unwrap(),
    )
}

fn recipes(items: &ItemRegistry) -> RecipeRegistry {
    RecipeRegistry::from_json(
        items,
        r#"{"recipes":[
            {"id":"pack","station":"workbench","shape":["III","III","III"],
             "key":{"I":"ingot"},"output":{"item":"block","count":1}},
            {"id":"unpack","station":"hand","shapeless":["block"],
             "output":{"item":"ingot","count":9}},
            {"id":"smelt_ore","station":"furnace","inputs":[{"item":"ore","count":1}],
             "time_ms":2000,"energy":0,"output":{"item":"ingot","count":1}}
        ]}"#,
    )
    .unwrap()
}

fn far_pos(x: i64, y: i64, z: i64) -> [Coord; 3] {
    [from_i64(x), from_i64(y), from_i64(z)].map(Option::unwrap)
}

fn pbox(items: &Arc<ItemRegistry>) -> Chest {
    Chest::new(PORTABLE_BOX_SLOTS, items.clone()).with_portable(true)
}

fn run(c: &mut Containers, intent: &Intent) -> Result<(), Reject> {
    let checked = ContainersDomain::check(&*c, intent)?;
    let mut stage = ContainersStage::default();
    ContainersDomain::apply(&*c, &mut stage, &checked.plan)?;
    commit(c, stage, 0);
    Ok(())
}

fn locked_access(owner: u64, peer: u32, device: u32) -> Access {
    let mut row = Access::placed(owner);
    assert!(row.install(owner, true));
    assert!(row.edit(owner, false, peer, true));
    assert!(row.edit(owner, true, device, true));
    row
}

#[test]
fn portable_drawer_locks_and_conversion_wire_together() {
    let items = registry();
    let rec = recipes(&items);
    let mut c = Containers::new(items.clone());
    c.set_pairs(pairs(&rec));

    let drawer_pos = far_pos(4_500_000_000, 64, -3_200_000_000);
    let box_pos = shift(drawer_pos, [1, 0, 0]);
    let owner = (1u64 << 33) + 42;
    let peer = 7u32;

    // 创建换算抽屉并写入收货顺序、加深容量与锁。
    let spec = drawer_spec("base:drawer_convert").unwrap();
    let mut stage = ContainersStage::default();
    stage.create_drawer(drawer_pos, spec);
    stage.set_access(box_pos, Some(locked_access(owner, peer, 2)));
    commit(&mut c, ContainersStage::decode(&stage.encode()).unwrap(), 0);

    let d0 = c.get(drawer_pos).unwrap().clone();
    let (ranked, rank) = cycle_rank(d0.cap_word());
    assert_eq!((rank, ranked & CONVERT_FLAG), (1, CONVERT_FLAG));
    assert_eq!(rank_of_word(ranked), 1);
    let deepened = deepen(spec.cap, cap_of_word(ranked)).unwrap();
    let word = (ranked & !cap_of_word(ranked)) | deepened;
    c.insert(drawer_pos, d0.with_cap_word(word));

    // 验证路由、容量与视图联动。
    let (ingot, block) = (ResKey::plain("ingot"), ResKey::plain("block"));
    let dr = c.get(drawer_pos).unwrap();
    assert_eq!(route_slot(dr, Some(c.pairs()), 0, &block), 1);
    assert_eq!(route_slot(dr, Some(c.pairs()), 1, &ingot), 0);
    let put = Intent::Transfer {
        pos: drawer_pos,
        slot: 1,
        count: 20,
        dir: Dir::FromPlayer,
        key: block.clone(),
        expect: None,
    };
    run(&mut c, &put).unwrap();
    let dr = c.get(drawer_pos).unwrap();
    let view = shown(dr, Some(c.pairs()));
    assert_eq!(view, [Some((ingot, 180)), Some((block.clone(), 20))]);
    assert_eq!(shown_cap(dr, 1), Some(deepened / 9));
    assert!(large_room(dr, Some(c.pairs()), &block).unwrap() > 0);

    // 便携箱挂载锁与防套娃标记，经打包/解包与存档往返保持一致。
    let red = "base:portable_box_red";
    assert_eq!(lock_slots(red), Some(PORTABLE_BOX_SLOTS));
    let stone_id = items.id("stone").unwrap();
    let mut raw = vec![None; PORTABLE_BOX_SLOTS];
    raw[0] = Some(ItemStack::new(stone_id, 64));
    let packed = pack_box_item(&items, red, &raw).unwrap();
    assert_eq!(unpack_box_item(&items, packed).unwrap()[0], raw[0]);
    let mut box_chest = pbox(&items);
    box_chest.give(ItemStack::new(stone_id, 64));
    c.insert(box_pos, box_chest);

    // 互换两容器坐标：锁、便携标记、换算标记与收货顺序必须一起搬走。
    let mut swap = ContainersStage::default();
    swap.relocate([(drawer_pos, box_pos), (box_pos, drawer_pos)]);
    commit(&mut c, ContainersStage::decode(&swap.encode()).unwrap(), 0);

    let mut back = Containers::decode(&c.encode().unwrap(), items.clone()).unwrap();
    back.set_pairs(pairs(&rec));
    let moved_drawer = back.get(box_pos).unwrap();
    let moved_box = back.get(drawer_pos).unwrap();
    assert!(moved_drawer.converting());
    assert_eq!(rank_of_word(moved_drawer.cap_word()), 1);
    assert_eq!(moved_drawer.slot_cap(), Some(deepened));
    assert!(moved_box.is_portable());
    assert_eq!(moved_box.cap_word() & PORTABLE_FLAG, PORTABLE_FLAG);
    assert_eq!(comparator_level(moved_box.slots(), &items), 1);
    let nest = Intent::Put {
        pos: drawer_pos,
        stacks: vec![(ResKey::plain("portable_box"), 1)],
        expect: None,
    };
    assert!(run(&mut back, &nest).is_err());

    // 锁跟随便携箱来到 drawer_pos，原 box_pos 恢复无锁。
    assert!(c.locks.allows(drawer_pos, owner));
    assert!(c.locks.allows(drawer_pos, u64::from(peer)));
    assert!(!c.locks.allows(drawer_pos, 999));
    assert!(c.locks.allows(box_pos, 999));
}

#[test]
fn stage_and_state_codecs_reject_damaged_truncated_and_invalid_payloads() {
    let items = registry();
    let pos = far_pos(-2_500_000_000, 12, 8_000_000_000);
    let dest = shift(pos, [0, 1, 0]);
    let owner = (1u64 << 32) + 9;
    let access = locked_access(owner, 11, 3);

    let mut stage = ContainersStage::default();
    stage.relocate([(pos, dest)]);
    stage.set_access(pos, Some(access.clone()));
    let drawer_write = Write::Drawer(
        CONVERT_FLAG | 2304,
        vec![Some((ResKey::plain("ingot"), 18))],
    );
    stage.put(pos, drawer_write);
    let encoded_stage = stage.encode();
    assert_eq!(ContainersStage::decode(&encoded_stage).unwrap(), stage);
    for end in 0..encoded_stage.len() {
        assert!(ContainersStage::decode(&encoded_stage[..end]).is_err());
    }
    let mut extra_stage = encoded_stage.clone();
    extra_stage.push(0xAA);
    assert!(ContainersStage::decode(&extra_stage).is_err());
    let mut bad_stage_ver = vec![99u8];
    bad_stage_ver.extend(0u32.to_le_bytes());
    assert!(ContainersStage::decode(&bad_stage_ver).is_err());

    // 非法格数（0 与 MAX_SLOTS + 1）和未知写入类型均被拒收。
    for bad_slots in [0u32, MAX_SLOTS + 1] {
        let mut buf = vec![1u8];
        buf.extend(1u32.to_le_bytes());
        put3(&mut buf, pos);
        buf.push(1);
        buf.extend(bad_slots.to_le_bytes());
        assert!(ContainersStage::decode(&buf).is_err());
    }
    let mut bad_tag = vec![1u8];
    bad_tag.extend(1u32.to_le_bytes());
    put3(&mut bad_tag, pos);
    bad_tag.push(255);
    assert!(ContainersStage::decode(&bad_tag).is_err());

    // 锁表编码拒收无效锁状态、保留设备位 0 与无载荷窗口头。
    let mut locks = Locks::default();
    locks.set(pos, Some(access.clone().into()));
    let encoded_locks = locks.encode().unwrap();
    let mut bad_state = encoded_locks.clone();
    let pos_len = encoded_locks.len() - (8 + 1 + 2 + 4 + 1);
    bad_state[pos_len + 8] = 2;
    assert!(Locks::decode(&bad_state).is_err());
    let mut bad_dev = encoded_locks.clone();
    *bad_dev.last_mut().unwrap() |= 1;
    assert!(Locks::decode(&bad_dev).is_err());
    assert!(Access::window(&access.owner_window(Vec::new(), owner)).is_err());

    // 容器状态拒收非法格数、非法版本与截断载荷。
    let mut c = Containers::new(items.clone());
    c.insert(pos, Chest::new(1, items.clone()).with_portable(true));
    let good = c.encode().unwrap();
    for end in 0..good.len() {
        assert!(Containers::decode(&good[..end], items.clone()).is_err());
    }
    let mut bad_ver = good.clone();
    bad_ver[0] = 0;
    assert!(Containers::decode(&bad_ver, items.clone()).is_err());
    let mut zero_slots = vec![mw_mod_containers::VERSION];
    zero_slots.extend(1u32.to_le_bytes());
    put3(&mut zero_slots, pos);
    zero_slots.extend([0u32; 2].into_iter().flat_map(u32::to_le_bytes));
    assert!(Containers::decode(&zero_slots, items).is_err());
}

#[test]
fn furnace_steps_are_deterministic_across_step_schedules() {
    let items = registry();
    let rec = recipes(&items);
    let ore = items.id("ore").unwrap();
    let coal = items.id("coal").unwrap();
    let pos = far_pos(3_000_000_000, 70, 5_000_000_000);

    let run_schedule = |steps: &[u64]| -> Vec<u8> {
        let mut slots = vec![None; FURNACE_SLOTS];
        slots[0] = Some(ItemStack::new(ore, 5));
        slots[FURNACE_FUEL_SLOT as usize] = Some(ItemStack::new(coal, 2));
        let mut burn = Burn::default();
        for &dt in steps {
            step_furnace(&mut slots, &mut burn, &items, &rec, dt);
        }
        let mut c = Containers::new(items.clone());
        c.insert(pos, Chest::furnace(slots, burn, items.clone()));
        let out = &c.get(pos).unwrap().slots()[FURNACE_OUTPUT_SLOT as usize];
        assert!(out.is_some());
        c.encode_furnaces().unwrap()
    };

    let fine: Vec<u64> = std::iter::repeat_n(250, 40).collect();
    let mixed = [300, 700, 1_500, 500, 2_000, 1_000, 4_000];
    let bytes_fine = run_schedule(&fine);
    assert_eq!(bytes_fine, run_schedule(&mixed));
    assert_eq!(bytes_fine, run_schedule(&[10_000]));
}

#[test]
fn far_64bit_coords_isolate_portable_boxes_drawers_and_locks() {
    let items = registry();
    let pos_a = far_pos(12_000_000_000, 64, -18_000_000_000);
    let pos_b = shift(pos_a, [1, 0, 0]);
    let origin = far_pos(0, 64, 0);

    let mut c = Containers::new(items.clone());
    let mut seen = Seen::default();
    let d = Chest::new(1, items.clone()).with_cap_word(CONVERT_FLAG | 2304);
    [(pos_a, pbox(&items)), (pos_b, d), (origin, pbox(&items))]
        .into_iter()
        .for_each(|(p, ch)| drop(c.insert(p, ch)));
    let _ = c.changed_since(&mut seen);

    let mut stage = ContainersStage::default();
    stage.set_access(pos_a, Some(locked_access((1u64 << 34) + 5, 3, 1)));
    commit(&mut c, stage, 0);

    let stone = items.id("stone").unwrap();
    c.modify_slots(pos_a, PORTABLE_BOX_SLOTS, |chest, _, _| {
        chest.give(ItemStack::new(stone, 12));
    });
    assert_eq!(c.changed_since(&mut seen), Some(vec![pos_a]));

    let restored = Containers::decode(&c.encode().unwrap(), items).unwrap();
    assert_eq!(restored.get(pos_a).unwrap().total(), 12);
    assert_eq!(restored.get(pos_b).unwrap().total(), 0);
    assert_eq!(restored.get(origin).unwrap().total(), 0);
    assert!(restored.get(pos_a).unwrap().is_portable());
    assert!(restored.get(pos_b).unwrap().converting());
    assert!(restored.get(origin).unwrap().is_portable());

    let locks_back = Locks::decode(&c.locks.encode().unwrap()).unwrap();
    assert!(!locks_back.allows(pos_a, 99));
    assert!(locks_back.allows(pos_b, 99));
    assert!(locks_back.allows(origin, 99));
}
