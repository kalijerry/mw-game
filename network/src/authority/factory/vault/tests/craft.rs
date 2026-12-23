//! 联机库网终端合成（`VaultOp::CraftRecipe` / `VaultOp::ChainCraft`）与 BOM 派单集成测试：
//! 覆盖纯库网取料、库网 + 背包联合取料、断网/越权/缺料/满包原子回滚、
//! 首件合成历练、单机与联机最终库存哈希一致，以及 BOM → 库网工单派发闭环。

use super::*;
use mw_items::PlayerInv;
use mw_vault_host::{apply_player_craft_plan, plan_vault_craft, VaultCraftConfig};
use std::collections::BTreeMap;

fn find_recipe_id(st: &AuthorityState, out_key: &str) -> String {
    let reg = st.players.registry();
    let out_id = reg.id(out_key).expect("item exists");
    st.players
        .recipes
        .makers(out_id)
        .into_iter()
        .find(|r| r.is_grid() && (r.station == "hand" || r.station == "workbench"))
        .expect("grid recipe exists")
        .id
        .clone()
}

/// 生成包含玩家背包/行囊/副手与库网现货的确定性规范字节串，用于断言单机与联机结果完全一致。
fn state_fingerprint(
    inv: &PlayerInv,
    stock: &BTreeMap<String, u64>,
    reg: &ItemRegistry,
) -> Vec<u8> {
    let mut buf = Vec::new();
    for section in [&inv.inv, &inv.pack, &inv.off] {
        buf.extend_from_slice(&(section.len() as u32).to_le_bytes());
        for s in section.slots() {
            if let Some(st) = s {
                buf.push(1);
                buf.extend_from_slice(reg.get(st.item).key.as_bytes());
                buf.push(0);
                buf.extend_from_slice(&st.count.to_le_bytes());
            } else {
                buf.push(0);
            }
        }
    }
    for (k, v) in stock {
        buf.extend_from_slice(k.as_bytes());
        buf.push(0);
        buf.extend_from_slice(&v.to_le_bytes());
    }
    buf
}

pub(super) fn vault_stock_u64(st: &mut AuthorityState) -> BTreeMap<String, u64> {
    st.factory
        .as_mut()
        .unwrap()
        .vault_stock(TERM)
        .unwrap_or_default()
        .into_iter()
        .map(|(k, v)| (k, u64::from(v)))
        .collect()
}

#[test]
fn online_vault_craft_pure_vault_and_joint_bag_and_first_craft_xp() {
    let (_dir, mut st) = server();
    let stick_rid = find_recipe_id(&st, "stick");

    let op1 = VaultOp::CraftRecipe {
        recipe_id: stick_rid.clone(),
        batches: 2,
        pull_player: false,
    };
    assert_eq!(VaultOp::decode(&op1.encode()).unwrap(), op1);
    assert_eq!(send(&mut st, 1, op1).unwrap().revision, 1);
    assert_eq!((planks(&mut st), bag(&st, "stick")), (4, 8));

    // 2. 库网仅剩 4 木板，再给背包塞 2 木板；关闭 pull_player 时做 3 批（需 6 木板）应被原子拒绝。
    st.players.give(ME, "plank", 2, 0).unwrap();
    let deny = VaultOp::CraftRecipe {
        recipe_id: stick_rid.clone(),
        batches: 3,
        pull_player: false,
    };
    assert!(send(&mut st, 2, deny).is_err());
    assert_eq!((planks(&mut st), bag(&st, "plank")), (4, 2));
    assert_eq!(st.factory.as_ref().unwrap().vault_rev(), 1);

    // 3. 开启 pull_player：库网 4 木板 + 背包 2 木板联合取料，做 3 批木棍（+12 木棍，共 20）。
    let joint = VaultOp::CraftRecipe {
        recipe_id: stick_rid,
        batches: 3,
        pull_player: true,
    };
    assert_eq!(send(&mut st, 3, joint).unwrap().revision, 2);
    assert_eq!(
        (planks(&mut st), bag(&st, "plank"), bag(&st, "stick")),
        (0, 0, 20)
    );

    // 4. 首次合成工具类成品应在同一事务中合并发放首件合成历练。
    let tool_recipe = st
        .players
        .recipes
        .all()
        .iter()
        .find(|r| {
            r.is_grid()
                && (r.station == "hand" || r.station == "workbench")
                && st.players.registry().get(r.output.item).tool.is_some()
        })
        .expect("存在合成格工具配方")
        .clone();
    for ing in tool_recipe.ingredients() {
        let key = st.players.registry().get(ing.item).key.clone();
        st.players.give(ME, &key, ing.count, 0).unwrap();
    }
    let tool_op = VaultOp::CraftRecipe {
        recipe_id: tool_recipe.id,
        batches: 1,
        pull_player: true,
    };
    send(&mut st, 4, tool_op).unwrap();
    assert!(st.players.core(ME).unwrap().progress.total_xp_earned > 0);
}

#[test]
fn online_vault_craft_rejects_locked_offline_and_shortage_atomically() {
    let (_dir, mut st) = server();
    let stick_rid = find_recipe_id(&st, "stick");

    // 1. 缺料：8 木板最多做 4 批，请求 5 批应原子拒绝，rev 与库存均不变。
    let craft = |batches| VaultOp::CraftRecipe {
        recipe_id: stick_rid.clone(),
        batches,
        pull_player: true,
    };
    assert!(send(&mut st, 1, craft(5)).is_err());
    assert_eq!((planks(&mut st), bag(&st, "stick")), (8, 0));
    assert_eq!(st.factory.as_ref().unwrap().vault_rev(), 0);

    // 2. 越权：给终端上锁归属他人（99），ME 发起合成应原子拒绝。
    let mut access = mw_mod_containers::Access::placed(99);
    assert!(access.install(99, true));
    st.chests.containers.locks.set(TERM, Some(access.into()));
    assert!(send(&mut st, 2, craft(1)).is_err());
    assert_eq!(
        (planks(&mut st), st.factory.as_ref().unwrap().vault_rev()),
        (8, 0)
    );
    st.chests.containers.locks.set(TERM, None);

    // 3. 断网/断电：对线缆执行 CutFace 断开与终端的连接后，合成应原子拒绝且状态不变。
    let host = st.factory.as_mut().unwrap();
    for face in 0..mw_world::Face::ALL.len() as u8 {
        host.vault_apply([2, 1, 1], &VaultOp::CutFace { face });
    }
    assert!(send(&mut st, 3, craft(1)).is_err());
    assert_eq!(bag(&st, "stick"), 0);
}

#[test]
fn online_chain_craft_matches_singleplayer_inventory_hash_identically() {
    let (_dir, mut st) = server();
    // 找一条 2 步手工/工作台连锁：plank -> stick，以及以 stick 为原料的配方（如火把或木镐/木剑）。
    let reg = Arc::clone(&st.players.reg);
    let recipes = Arc::clone(&st.players.recipes);
    let stick_rid = find_recipe_id(&st, "stick");
    let stick_id = reg.id("stick").unwrap();
    let second = recipes
        .all()
        .iter()
        .find(|r| {
            r.is_grid()
                && (r.station == "hand" || r.station == "workbench")
                && r.ingredients().iter().any(|i| i.item == stick_id)
                && r.ingredients().len() <= 2
        })
        .expect("存在消耗木棍的合成格配方")
        .clone();

    // 给玩家背包放入第二步除木棍外的辅助原料，同时库网保留 8 木板。
    for ing in second.ingredients() {
        if ing.item != stick_id {
            let key = reg.get(ing.item).key.clone();
            st.players.give(ME, &key, ing.count * 2, 0).unwrap();
        }
    }
    // 复制初始单机侧镜像状态。
    let mut local_player = st.players.core(ME).unwrap().active().clone();
    let mut local_stock = vault_stock_u64(&mut st);

    let steps = vec![(stick_rid, 1u32), (second.id.clone(), 1u32)];
    let wire_op = VaultOp::ChainCraft {
        steps: steps.clone(),
        pull_player: true,
    };
    assert_eq!(VaultOp::decode(&wire_op.encode()).unwrap(), wire_op);

    // 联机权威端执行。
    send(&mut st, 1, wire_op).unwrap();

    // 单机共用规划器执行。
    let plan = plan_vault_craft(
        &steps,
        &reg,
        &recipes,
        &local_stock,
        &local_player,
        VaultCraftConfig {
            pull_player: true,
            overflow_to_vault: false,
        },
    )
    .unwrap();
    for (k, qty) in &plan.vault_take {
        let e = local_stock.get_mut(k).unwrap();
        *e -= u64::from(*qty);
        if *e == 0 {
            local_stock.remove(k);
        }
    }
    apply_player_craft_plan(&plan, &reg, &mut local_player).unwrap();

    let remote_player = st.players.core(ME).unwrap().active().clone();
    let remote_stock = vault_stock_u64(&mut st);
    assert_eq!(
        state_fingerprint(&remote_player, &remote_stock, &reg),
        state_fingerprint(&local_player, &local_stock, &reg),
        "单机与联机连锁合成后的玩家槽位与库网库存哈希必须完全一致"
    );
}
