//! `mw_items::fill_plan` 纯规则规划器单测：覆盖 1×、最大批量、不可堆叠封顶、补齐、
//! 部分填料、小堆优先、合成格原位复用、满包原位交换、满包中止、多源优先级与附加数据校验。

use std::collections::BTreeMap;

use mw_items::fill_plan::{
    plan_fill, sort_container_coords, ContainerSnap, FillError, FillMode, FillSnapshot, FillSource,
};
use mw_items::player::{GRID_SLOTS, HOTBAR};
use mw_items::{Inventory, ItemData, ItemRegistry, ItemStack, PlayerInv, RecipeRegistry};

fn setup() -> (ItemRegistry, RecipeRegistry) {
    let items = ItemRegistry::from_json(
        r#"{
            "items": [
                {"key": "plank", "name": "木板", "category": "block", "max_stack": 64},
                {"key": "stick", "name": "木棍", "category": "material", "max_stack": 64},
                {"key": "cobble", "name": "圆石", "category": "block", "max_stack": 64},
                {"key": "bucket", "name": "空桶", "category": "tool", "max_stack": 1},
                {"key": "workbench", "name": "工作台", "category": "device", "max_stack": 64},
                {"key": "soup", "name": "木桶汤", "category": "other", "max_stack": 1}
            ]
        }"#,
    )
    .unwrap();
    let recipes = RecipeRegistry::from_json(
        &items,
        r#"{
            "recipes": [
                {
                    "id": "make_bench",
                    "station": "hand",
                    "shape": ["PP", "PP"],
                    "key": {"P": "plank"},
                    "output": {"item": "workbench", "count": 1}
                },
                {
                    "id": "make_soup",
                    "station": "workbench",
                    "shape": ["B", "P", "S"],
                    "key": {"B": "bucket", "P": "plank", "S": "stick"},
                    "output": {"item": "soup", "count": 1}
                }
            ]
        }"#,
    )
    .unwrap();
    (items, recipes)
}

fn total_by_kind(player: &PlayerInv, boxes: &[ContainerSnap]) -> BTreeMap<(u32, Option<u32>), u64> {
    let mut map = BTreeMap::new();
    let mut add = |slots: &[Option<ItemStack>]| {
        for s in slots.iter().flatten() {
            *map.entry((s.item.0, s.data.map(|d| d.0))).or_insert(0) += u64::from(s.count);
        }
    };
    add(player.inv.slots());
    add(player.pack.slots());
    add(player.off.slots());
    add(player.grid.slots());
    for c in boxes {
        add(&c.slots);
    }
    map
}

fn apply_plan_local(
    player: &mut PlayerInv,
    boxes: &mut [ContainerSnap],
    plan: &mw_items::fill_plan::FillPlan,
) {
    for p in &plan.pulls {
        match p.source {
            FillSource::PlayerMain | FillSource::PlayerHotbar => {
                player.inv.take_from(p.slot, p.stack.count).unwrap();
            }
            FillSource::PlayerPack => {
                player.pack.take_from(p.slot, p.stack.count).unwrap();
            }
            FillSource::PlayerOffhand => {
                player.off.take_from(p.slot, p.stack.count).unwrap();
            }
            FillSource::Container(pos) => {
                let c = boxes.iter_mut().find(|c| c.pos == pos).unwrap();
                let s = c.slots[p.slot].unwrap();
                c.slots[p.slot] =
                    (s.count > p.stack.count).then(|| s.with_count(s.count - p.stack.count));
            }
            FillSource::Grid => unreachable!(),
        }
    }
    for r in &plan.returns {
        let inv = match r.dest {
            FillSource::PlayerMain | FillSource::PlayerHotbar => &mut player.inv,
            FillSource::PlayerPack => &mut player.pack,
            _ => unreachable!(),
        };
        let next = match inv.get(r.dest_slot) {
            Some(cur) => cur.with_count(cur.count + r.stack.count),
            None => r.stack,
        };
        inv.set(r.dest_slot, Some(next));
    }
    for (i, s) in plan.target_grid.iter().enumerate().take(GRID_SLOTS) {
        player.grid.set(i, *s);
    }
}

#[test]
fn once_max_batch_and_non_stackable_cap() {
    let (items, recipes) = setup();
    let plank = items.id("plank").unwrap();
    let stick = items.id("stick").unwrap();
    let bucket = items.id("bucket").unwrap();

    let mut player = PlayerInv::new();
    player.inv.set(HOTBAR, Some(ItemStack::new(plank, 15)));
    let bench = recipes.get("make_bench").unwrap();
    let snap = FillSnapshot::from_player(&player, &[]);

    // 1× 填料
    let once = plan_fill(&items, &snap, bench, 2, FillMode::Once).unwrap();
    assert_eq!(once.batches, 1);
    assert_eq!(once.slots.len(), 4);
    assert!(once.slots.iter().all(|s| s.count == 1));

    // Shift 最大批量：15 / 4 = 3 批
    let max = plan_fill(&items, &snap, bench, 2, FillMode::MaxBatch).unwrap();
    assert_eq!(max.batches, 3);
    assert!(max.slots.iter().all(|s| s.count == 3));

    // 不可堆叠物品（空桶 max_stack=1）自动封顶为 1×，即使有 3 个空桶
    player.inv.set(HOTBAR + 1, Some(ItemStack::new(stick, 10)));
    player.inv.set(HOTBAR + 2, Some(ItemStack::new(bucket, 1)));
    player.inv.set(HOTBAR + 3, Some(ItemStack::new(bucket, 1)));
    let soup = recipes.get("make_soup").unwrap();
    let snap2 = FillSnapshot::from_player(&player, &[]);
    assert_eq!(
        plan_fill(&items, &snap2, soup, 2, FillMode::Once),
        Err(FillError::NeedsWorkbench)
    );
    let max_soup = plan_fill(&items, &snap2, soup, 3, FillMode::MaxBatch).unwrap();
    assert_eq!(max_soup.batches, 1);
    assert!(max_soup.slots.iter().all(|s| s.count == 1));
}

#[test]
fn top_up_missing_and_partial_fill() {
    let (items, recipes) = setup();
    let plank = items.id("plank").unwrap();
    let bench = recipes.get("make_bench").unwrap();

    // 合成格已有 3 块木板在 0 格、1 块在 1 格，背包还有 10 块：Ctrl+Shift 补齐到 3×（需补 8 块）
    let mut player = PlayerInv::new();
    player.grid.set(0, Some(ItemStack::new(plank, 3)));
    player.grid.set(1, Some(ItemStack::new(plank, 1)));
    player.inv.set(HOTBAR, Some(ItemStack::new(plank, 10)));
    let snap = FillSnapshot::from_player(&player, &[]);
    let plan = plan_fill(&items, &snap, bench, 2, FillMode::TopUpMissing).unwrap();
    assert_eq!(plan.batches, 3);
    let pulled: u32 = plan.pulls.iter().map(|p| p.stack.count).sum();
    assert_eq!(pulled, 8);

    // 部分填料：只有 2 块木板，填入前 2 格并输出其余 2 格缺口
    let mut poor = PlayerInv::new();
    poor.inv.set(HOTBAR, Some(ItemStack::new(plank, 2)));
    let snap_poor = FillSnapshot::from_player(&poor, &[]);
    let partial = plan_fill(&items, &snap_poor, bench, 2, FillMode::Partial).unwrap();
    assert_eq!(partial.batches, 0);
    assert_eq!(partial.slots.len(), 2);
    assert_eq!(partial.deficits.len(), 2);
}

#[test]
fn full_inventory_swap_in_place_and_clean_abort() {
    let (items, recipes) = setup();
    let plank = items.id("plank").unwrap();
    let cobble = items.id("cobble").unwrap();
    let bench = recipes.get("make_bench").unwrap();

    // 背包全满（0 空位）：第 9 格恰好有 4 块木板会被整格搬空，合成格 2 号格有无关圆石 → 原位交换成功！
    let mut player = PlayerInv::new();
    for i in 0..player.inv.len() {
        player.inv.set(i, Some(ItemStack::new(cobble, 64)));
    }
    player.inv.set(HOTBAR, Some(ItemStack::new(plank, 4)));
    player.grid.set(2, Some(ItemStack::new(cobble, 5)));
    let before = total_by_kind(&player, &[]);
    let snap = FillSnapshot::from_player(&player, &[]);
    let plan = plan_fill(&items, &snap, bench, 2, FillMode::Once).unwrap();
    assert_eq!(plan.returns.len(), 1);
    assert_eq!(plan.returns[0].dest_slot, HOTBAR);
    apply_plan_local(&mut player, &mut [], &plan);
    assert_eq!(total_by_kind(&player, &[]), before);
    assert_eq!(player.inv.get(HOTBAR), Some(ItemStack::new(cobble, 5)));

    // 真正无法归还：第 9 格有 10 块木板（只搬走 4 块不会腾空槽位），背包满且无处合并圆石 → InventoryFull
    let mut full = PlayerInv::new();
    for i in 0..full.inv.len() {
        full.inv.set(i, Some(ItemStack::new(cobble, 64)));
    }
    full.inv.set(HOTBAR, Some(ItemStack::new(plank, 10)));
    full.grid.set(2, Some(ItemStack::new(cobble, 5)));
    let snap_full = FillSnapshot::from_player(&full, &[]);
    assert_eq!(
        plan_fill(&items, &snap_full, bench, 2, FillMode::Once),
        Err(FillError::InventoryFull { need_slots: 1 })
    );
}

#[test]
fn multi_source_priority_small_stack_first_and_data_id_protection() {
    let (items, recipes) = setup();
    let plank = items.id("plank").unwrap();
    let bench = recipes.get("make_bench").unwrap();

    let mut player = PlayerInv::new();
    player.pack = Inventory::new(4);
    // 合成格 1 块，主包两堆（大堆 10、小堆 1），快捷栏 1 块，行囊 1 块，副手 1 块，两只邻近容器各 1 块
    player.grid.set(0, Some(ItemStack::new(plank, 1)));
    player.inv.set(HOTBAR, Some(ItemStack::new(plank, 10)));
    player.inv.set(HOTBAR + 1, Some(ItemStack::new(plank, 1)));
    player.inv.set(0, Some(ItemStack::new(plank, 1)));
    player.pack.set(0, Some(ItemStack::new(plank, 1)));
    player.off.set(0, Some(ItemStack::new(plank, 1)));
    let mut coords = vec![[5, 0, 0], [1, 0, 0], [1, 0, 0]];
    sort_container_coords([0, 0, 0], &mut coords);
    assert_eq!(coords, vec![[1, 0, 0], [5, 0, 0]]);
    let mut boxes = vec![
        ContainerSnap {
            pos: [1, 0, 0],
            slots: vec![Some(ItemStack::new(plank, 1))],
        },
        ContainerSnap {
            pos: [5, 0, 0],
            slots: vec![Some(ItemStack::new(plank, 1))],
        },
    ];
    let before = total_by_kind(&player, &boxes);
    // MaxBatch: 共 17 块 → 4 批需 16 块（复用格内 1 块 + 取主包小堆 1 + 主包大堆 10 + 快捷栏 1 + 行囊 1 + 副手 1 + 近箱 1）
    let snap = FillSnapshot::from_player(&player, &boxes);
    let plan = plan_fill(&items, &snap, bench, 2, FillMode::MaxBatch).unwrap();
    assert_eq!(plan.batches, 4);
    let sources: Vec<(FillSource, usize, u32)> = plan
        .pulls
        .iter()
        .map(|p| (p.source, p.slot, p.stack.count))
        .collect();
    assert_eq!(
        sources,
        vec![
            (FillSource::PlayerMain, HOTBAR + 1, 1),
            (FillSource::PlayerMain, HOTBAR, 10),
            (FillSource::PlayerHotbar, 0, 1),
            (FillSource::PlayerPack, 0, 1),
            (FillSource::PlayerOffhand, 0, 1),
            (FillSource::Container([1, 0, 0]), 0, 1),
        ]
    );
    apply_plan_local(&mut player, &mut boxes, &plan);
    assert_eq!(total_by_kind(&player, &boxes), before);

    // 附加数据严格保护：带 DataId（附魔/自定义载荷）的物品不会被当成普通配方原料消耗
    let mut enchanted_player = PlayerInv::new();
    let mut data = ItemData::new();
    data.insert("ench.v1".into(), vec![1, 2, 3]);
    let data_id = items.intern_data(data);
    enchanted_player.inv.set(
        HOTBAR,
        Some(ItemStack {
            item: plank,
            count: 8,
            data: data_id,
        }),
    );
    let snap_ench = FillSnapshot::from_player(&enchanted_player, &[]);
    assert!(matches!(
        plan_fill(&items, &snap_ench, bench, 2, FillMode::Once),
        Err(FillError::MissingIngredients { .. })
    ));
}
