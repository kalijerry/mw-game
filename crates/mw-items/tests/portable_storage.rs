//! 收纳袋、便携折叠储物箱与跨维个人绑定储物箱的纯规则与编解码测试。

use mw_items::save::{
    player_file_to_json, player_file_with_bound_from_json, player_file_with_bound_to_json,
};
use mw_items::storage::{
    bundle_item_weight, is_bundle_key, is_portable_box_key, item_for_portable_box_block,
    portable_box_block, storage_color,
};
use mw_items::{
    BoundChest, BundleContents, ItemRegistry, ItemStack, PlayerInv, PlayerProgress,
    PortableBoxPayload, PortableBoxSlot, StorageError, BUNDLE_MAX_WEIGHT, PORTABLE_BOX_SLOTS,
    STORAGE_COLORS,
};
use mw_payload::{export_payload, import_payload, Payload, PayloadError};

fn reg() -> ItemRegistry {
    ItemRegistry::from_json(
        r#"{"items":[
            {"key":"bundle","name":"收纳袋","category":"other","max_stack":1},
            {"key":"bundle_red","name":"红色收纳袋","category":"other","max_stack":1},
            {"key":"portable_box","name":"便携折叠储物箱","category":"block","max_stack":1},
            {"key":"portable_box_blue","name":"蓝色便携折叠储物箱","category":"block","max_stack":1},
            {"key":"bound_chest","name":"跨维个人绑定储物箱","category":"block","max_stack":64},
            {"key":"stone","name":"石头","category":"block","max_stack":64},
            {"key":"pearl","name":"晶球","category":"other","max_stack":16},
            {"key":"iron_pick","name":"铁镐","category":"tool","max_stack":1,
             "tool":{"kind":"pickaxe","tier":2,"speed_pct":400,"max_durability":120}}
        ]}"#,
    )
    .unwrap()
}

fn stack(r: &ItemRegistry, key: &str, count: u32) -> ItemStack {
    ItemStack::new(r.id(key).unwrap(), count)
}

#[test]
fn palette_keys_and_bundle_weights_match_contract() {
    assert_eq!(STORAGE_COLORS.len(), 16);
    assert!(is_bundle_key("bundle"));
    assert!(is_bundle_key("bundle_magenta"));
    assert!(!is_bundle_key("bundle_unknown"));
    assert!(is_portable_box_key("portable_box"));
    assert!(is_portable_box_key("base:portable_box_cyan"));
    assert!(!is_portable_box_key("chest"));
    assert_eq!(storage_color("bundle_red"), Some("red"));
    assert_eq!(storage_color("portable_box"), None);
    assert_eq!(
        portable_box_block("portable_box_blue").as_deref(),
        Some("base:portable_box_blue")
    );
    assert_eq!(
        item_for_portable_box_block("base:portable_box_blue").as_deref(),
        Some("portable_box_blue")
    );
    assert_eq!(bundle_item_weight(1), 64);
    assert_eq!(bundle_item_weight(16), 4);
    assert_eq!(bundle_item_weight(64), 1);
    assert_eq!(BUNDLE_MAX_WEIGHT, 64);
}

#[test]
fn bundle_conserves_mixed_weights_scrolls_and_extracts_with_data() {
    let r = reg();
    // 增容核不得篡改收纳袋权重。
    r.set_stack_factor(4);
    let bag = stack(&r, "bundle_red", 1);

    let (bag, rest) = r.bundle_insert(bag, stack(&r, "stone", 20)).unwrap();
    assert_eq!(rest, None);
    let (bag, rest) = r.bundle_insert(bag, stack(&r, "pearl", 12)).unwrap();
    assert_eq!(rest, Some(stack(&r, "pearl", 1))); // 20 + 11*4 = 64，剩余 1 件。

    let summary = r.bundle_summary(bag).unwrap();
    assert_eq!((summary.used_weight, summary.max_weight), (64, 64));
    assert_eq!(summary.entries.len(), 2);
    assert_eq!(summary.selected, 1);

    // 滚轮循环切换到石头并精准取出。
    let bag = r.bundle_scroll(bag, 1).unwrap();
    assert_eq!(r.bundle_summary(bag).unwrap().selected, 0);
    let (bag, taken) = r.bundle_take_selected(bag).unwrap();
    assert_eq!(taken, Some(stack(&r, "stone", 20)));
    assert_eq!(r.bundle_summary(bag).unwrap().used_weight, 44);

    // 取出剩下的晶球后，收纳袋清空并剥离载荷。
    let (bag, taken) = r.bundle_take_selected(bag).unwrap();
    assert_eq!(taken, Some(stack(&r, "pearl", 11)));
    assert!(bag.same_kind(&stack(&r, "bundle_red", 1)));

    // 不可堆叠工具保留耐久数据且占满 64 权重。
    let worn = r.damage_tool(stack(&r, "iron_pick", 1), 17).unwrap();
    let (bag, rest) = r.bundle_insert(bag, worn).unwrap();
    assert_eq!(rest, None);
    assert_eq!(r.bundle_summary(bag).unwrap().used_weight, 64);
    let (_, extra) = r.bundle_insert(bag, stack(&r, "stone", 1)).unwrap();
    assert_eq!(extra, Some(stack(&r, "stone", 1)));
    let (bag, out_pick) = r.bundle_take_selected(bag).unwrap();
    assert_eq!(r.tool_durability(out_pick.unwrap()), Some((103, 120)));
    assert_eq!(r.bundle_summary(bag).unwrap().used_weight, 0);
}

#[test]
fn bundle_rejects_nesting_and_corrupt_payloads() {
    let r = reg();
    let bag = stack(&r, "bundle", 1);
    assert_eq!(
        r.bundle_insert(bag, stack(&r, "bundle_red", 1)),
        Err(StorageError::NestingForbidden)
    );
    assert_eq!(
        r.bundle_insert(bag, stack(&r, "portable_box", 1)),
        Err(StorageError::NestingForbidden)
    );
    let bad_ver = Payload {
        domain: "bundle".into(),
        version: 9,
        bytes: vec![],
    };
    let tagged = r.with_payload(bag, &bad_ver).unwrap();
    assert_eq!(
        r.bundle_contents(tagged),
        Err(StorageError::UnknownVersion(9))
    );
    assert!(BundleContents::decode(&[0, 1, 2]).is_err());
}

#[test]
fn portable_box_round_trips_27_slots_and_forbids_nesting() {
    let r = reg();
    let mut slots = vec![None; PORTABLE_BOX_SLOTS];
    slots[0] = Some(stack(&r, "stone", 42));
    let worn = r.damage_tool(stack(&r, "iron_pick", 1), 9).unwrap();
    slots[5] = Some(worn);
    let (bag, _) = r
        .bundle_insert(stack(&r, "bundle", 1), stack(&r, "pearl", 3))
        .unwrap();
    slots[26] = Some(bag);

    let payload = PortableBoxPayload::from_slots(&r, &slots).unwrap().unwrap();
    let exported = export_payload(&payload, &r).unwrap().unwrap();
    let mut restored = PortableBoxPayload::default();
    import_payload(&mut restored, &exported, &r).unwrap();
    assert_eq!(restored, payload);
    assert_eq!(
        import_payload(
            &mut restored,
            &Payload {
                domain: "portable_box".into(),
                version: 2,
                bytes: vec![],
            },
            &r,
        ),
        Err(PayloadError::UnknownVersion(2))
    );

    let box_stack = r
        .with_portable_box_contents(stack(&r, "portable_box_blue", 1), Some(&payload))
        .unwrap();
    let summary = r.portable_box_summary(box_stack).unwrap();
    assert_eq!((summary.filled_slots, summary.total_slots), (3, 27));
    assert_eq!(summary.preview.len(), 3);
    assert_eq!(summary.hidden_kinds, 0);

    let loaded = r.portable_box_contents(box_stack).unwrap().unwrap();
    let back = loaded.into_slots(&r).unwrap();
    assert_eq!(back[0], Some(stack(&r, "stone", 42)));
    assert_eq!(r.tool_durability(back[5].unwrap()), Some((111, 120)));
    assert_eq!(r.bundle_summary(back[26].unwrap()).unwrap().used_weight, 12);

    // 禁止套娃放入自身或其他便携箱。
    let mut nested = vec![None; PORTABLE_BOX_SLOTS];
    nested[2] = Some(stack(&r, "portable_box", 1));
    assert_eq!(
        PortableBoxPayload::from_slots(&r, &nested),
        Err(StorageError::NestingForbidden)
    );
    let duplicate = PortableBoxPayload {
        slots: vec![
            PortableBoxSlot {
                slot: 3,
                key: "stone".into(),
                count: 1,
                data: Default::default(),
            },
            PortableBoxSlot {
                slot: 3,
                key: "stone".into(),
                count: 2,
                data: Default::default(),
            },
        ],
    };
    assert_eq!(duplicate.encode(), Err(StorageError::DuplicateSlot));

    // 空箱不写载荷，保持可归并身份。
    let empty_box = r.with_portable_box_contents(box_stack, None).unwrap();
    assert!(empty_box.same_kind(&stack(&r, "portable_box_blue", 1)));

    // 超 MAX_BYTES 非空箱必须由 export_payload 显式报错，绝不静默抹成 None（空箱）。
    let mut big_data = std::collections::BTreeMap::new();
    big_data.insert("blob".into(), vec![0x5a; mw_payload::MAX_BYTES + 16]);
    let oversized = PortableBoxPayload {
        slots: vec![PortableBoxSlot {
            slot: 0,
            key: "stone".into(),
            count: 1,
            data: big_data,
        }],
    };
    assert!(matches!(
        export_payload(&oversized, &r),
        Err(PayloadError::TooLarge(_))
    ));
    // 非空校验失败同样不得静默变成 None（空箱）。
    let dup_exported = export_payload(&duplicate, &r).unwrap().unwrap();
    assert!(import_payload(&mut restored, &dup_exported, &r).is_err());
}

#[test]
fn bundle_rejects_overweight_count_and_stacked_mutation() {
    let r = reg();
    // 编码总件数超过 64（最小单位权重 1）必须被解码拒绝。
    let mut w = mw_payload::Writer::new();
    w.u32(0).u32(2);
    w.str("stone").u32(40).u32(0);
    w.str("pearl").u32(25).u32(0);
    assert_eq!(
        BundleContents::decode(&w.finish()),
        Err(StorageError::WeightExceeded)
    );
    // 异常堆叠态（count != 1）不得原地改写多份拷贝。
    let stacked_bag = stack(&r, "bundle", 2);
    assert_eq!(
        r.bundle_insert(stacked_bag, stack(&r, "stone", 1)),
        Err(StorageError::InvalidCount)
    );
    assert_eq!(
        r.bundle_take_selected(stacked_bag),
        Err(StorageError::InvalidCount)
    );
    assert_eq!(
        r.bundle_scroll(stacked_bag, 1),
        Err(StorageError::InvalidCount)
    );
}

#[test]
fn bound_chest_persists_in_player_file_with_backward_compatibility() {
    let r = reg();
    let (survival, creative) = (PlayerInv::new(), PlayerInv::new());
    let plain = player_file_to_json(&r, "survival", &survival, &creative);
    assert!(!plain.contains("bound_chest"));
    let (_, _, _, _, empty_bound) = player_file_with_bound_from_json(&r, &plain).unwrap();
    assert!(empty_bound.is_empty());

    let mut bound = BoundChest::new();
    bound.inventory_mut().set(0, Some(stack(&r, "stone", 64)));
    bound.inventory_mut().set(
        26,
        Some(r.damage_tool(stack(&r, "iron_pick", 1), 12).unwrap()),
    );
    let saved = player_file_with_bound_to_json(
        &r,
        "survival",
        &survival,
        &creative,
        PlayerProgress::default(),
        &bound,
    );
    let (_, _, _, _, loaded) = player_file_with_bound_from_json(&r, &saved).unwrap();
    assert_eq!(loaded, bound);
}
