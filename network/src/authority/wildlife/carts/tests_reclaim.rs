//! 容器矿车收回（`op = 3`）防刷物/防吞物回归测试，以及编解码与配置边界校验测试。

use super::tests::{install_floor, make_auth};
use super::*;
use crate::authority::command::AuthorityCommand;
use crate::authority::death_scatter::DROP_CAP;
use crate::authority::exec::execute_command;
use crate::authority::grants::hash_ticket;
use crate::authority::load_tickets::loader::{BaseChunkLoaders, BaseLoaderConfig};
use crate::authority::load_tickets::portal::PortalTicketConfig;
use crate::authority::load_tickets::TicketHost;
use crate::dimension::DimScope;
use mw_items::ItemStack;
use mw_mod_drops::{DropsSnapshot, DROPS_ID};
use mw_mod_player::{Intent, Op, PlayerDomain, PlayerStage};
use mw_runtime::action::{Domain, ResKey};
use mw_runtime::RawCmd;
use mw_session::{OpId, PlayerId};
use mw_transport::CART_CHEST_KIND;
use mw_world::{BlockPos, ChunkPos, MAX_TICKET_RADIUS};

fn setup_player_and_loaded_cart(
    fill_inventory: bool,
) -> (
    crate::authority::state::AuthorityState,
    Arc<ItemRegistry>,
    [u8; 32],
    PlayerId,
    u64,
) {
    let (mut st, items) = make_auth();
    install_floor(&mut st, ChunkPos::new(0, 0, 0));
    let player = PlayerId(1);
    let ticket = [1u8; 32];
    st.grants
        .grant(hash_ticket(&ticket), player, 1, ChunkPos::new(0, 0, 0))
        .unwrap();
    st.players.admit(player, None, [2.5, 1.0, 2.5], 0);
    st.ensure_player(player, &ticket, 0).unwrap();
    st.stand_for_test(player, [2.5, 1.0, 2.5]);
    assert!(
        st.player_feet(player).is_some(),
        "测试玩家必须处于在线站立态"
    );
    if fill_inventory {
        // 用不可堆叠的木镐填满主背包（36 格），确认生存模式无法再收进矿车物品。
        let pick_id = items.id("wooden_pick").expect("wooden_pick");
        let core = st.players.state.core(player.0).unwrap().clone();
        let inv_len = core.active().inv.slots().len();
        for _ in 0..inv_len {
            let snap = st.players.snap(player, Some([2.5, 1.0, 2.5]));
            let intent = Intent {
                player: player.0,
                expect_rev: None,
                op: Op::Give {
                    key: ResKey::plain("wooden_pick"),
                    count: 1,
                },
            };
            let checked = PlayerDomain::check(&snap, &intent).unwrap();
            let mut stage = PlayerStage::default();
            PlayerDomain::apply(&snap, &mut stage, &checked.plan).unwrap();
            st.players.commit_stage(stage, 0);
        }
        assert!(st
            .players
            .core(player)
            .unwrap()
            .active()
            .inv
            .slots()
            .iter()
            .all(|s| s.is_some_and(|st| st.item == pick_id)));
    }
    let cart_id = st
        .wildlife
        .spawn_vehicle(CART_CHEST_KIND, [2_500, 1_125, 2_500], 0)
        .unwrap();
    let rec = st
        .wildlife
        .carts
        .ensure(cart_id, CART_CHEST_KIND, &items)
        .unwrap();
    rec.container
        .as_mut()
        .unwrap()
        .give(ItemStack::new(items.id("stone").unwrap(), 10));
    rec.container
        .as_mut()
        .unwrap()
        .give(ItemStack::new(items.id("coal").unwrap(), 5));
    (st, items, ticket, player, cart_id)
}

#[test]
fn reclaim_loaded_chest_cart_with_full_backpack_refuses_without_duping() {
    let (mut st, _, ticket, _player, cart_id) = setup_player_and_loaded_cart(true);
    let cmd = AuthorityCommand::Boat {
        op: 3,
        id: cart_id,
        pos_mm: [2_500, 1_125, 2_500],
    };
    let res = execute_command(
        &mut st,
        &ticket,
        OpId(1),
        &DimScope::main(),
        &cmd.encode().unwrap(),
        &cmd,
        ChunkPos::new(0, 0, 0),
    );
    assert!(res.is_err(), "背包已满时收回容器矿车必须被拒绝");
    assert_eq!(
        st.world.revision(DROPS_ID).unwrap(),
        0,
        "掉落域修订不得变化"
    );
    assert!(st.wildlife.vehicle(cart_id).is_some(), "拒绝后矿车须保留");
    assert_eq!(
        st.wildlife
            .carts
            .get(cart_id)
            .unwrap()
            .container
            .as_ref()
            .unwrap()
            .total(),
        15,
        "车内货物须原样保留"
    );
    let drops = st
        .world
        .snapshot_of::<DropsSnapshot>(DROPS_ID)
        .unwrap()
        .1
        .drops
        .len();
    assert_eq!(drops, 0, "背包已满拒绝时绝不能先散落任何掉落物（防刷物）");
}

#[test]
fn reclaim_loaded_chest_cart_scatters_atomically_and_returns_cart() {
    let (mut st, items, ticket, player, cart_id) = setup_player_and_loaded_cart(false);
    let cmd = AuthorityCommand::Boat {
        op: 3,
        id: cart_id,
        pos_mm: [2_500, 1_125, 2_500],
    };
    execute_command(
        &mut st,
        &ticket,
        OpId(1),
        &DimScope::main(),
        &cmd.encode().unwrap(),
        &cmd,
        ChunkPos::new(0, 0, 0),
    )
    .unwrap();
    assert!(st.wildlife.vehicle(cart_id).is_none());
    assert!(st.wildlife.carts.get(cart_id).is_none());
    let drops = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
    let total_dropped: u32 = drops.drops.iter().map(|d| d.count).sum();
    assert_eq!(total_dropped, 15, "车内 15 件货物须全部守恒散落");
    let cart_item = items.id("cart_chest").unwrap();
    let owned: u32 = st
        .players
        .core(player)
        .unwrap()
        .active()
        .inv
        .slots()
        .iter()
        .flatten()
        .filter(|s| s.item == cart_item)
        .map(|s| s.count)
        .sum();
    assert_eq!(owned, 1, "玩家须收到 1 辆运输箱矿车");
}

#[test]
fn reclaim_loaded_chest_cart_at_drop_cap_refuses_without_giving_cart() {
    let (mut st, items, ticket, player, cart_id) = setup_player_and_loaded_cart(false);
    // 填至 DROP_CAP - 1：矿车内含 2 堆（stone + coal），必须整体拒绝收回。
    let mut rev = st.world.revision(DROPS_ID).unwrap();
    let mut lines = Vec::new();
    for i in 0..(DROP_CAP - 1) {
        lines.push(format!("spawn {} 2000 2500 0 0 0 0 1 0", 1000 + i));
    }
    st.world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 9,
            op: rev + 1,
            expected_revision: rev,
            payload: lines.join("\n").into_bytes(),
        })
        .unwrap();
    rev += 1;
    let cmd = AuthorityCommand::Boat {
        op: 3,
        id: cart_id,
        pos_mm: [2_500, 1_125, 2_500],
    };
    let res = execute_command(
        &mut st,
        &ticket,
        OpId(1),
        &DimScope::main(),
        &cmd.encode().unwrap(),
        &cmd,
        ChunkPos::new(0, 0, 0),
    );
    assert!(res.is_err(), "掉落上限不足时必须拒绝收回");
    assert_eq!(st.world.revision(DROPS_ID).unwrap(), rev);
    assert!(st.wildlife.vehicle(cart_id).is_some());
    let cart_item = items.id("cart_chest").unwrap();
    let owned: u32 = st
        .players
        .core(player)
        .unwrap()
        .active()
        .inv
        .slots()
        .iter()
        .flatten()
        .filter(|s| s.item == cart_item)
        .map(|s| s.count)
        .sum();
    assert_eq!(owned, 0, "拒绝收回时不得发放矿车物品");
}

#[test]
fn cart_codec_loader_and_portal_config_reject_invalid_values() {
    let (reg, _) = mw_sandbox::builtin().unwrap();
    let items = Arc::new(reg);
    let stone = items.id("stone").unwrap();
    let mut chest = Chest::new(5, items.clone());
    let _ = chest.set_slot(0, Some(ItemStack::new(stone, 1)));
    let mut map = BTreeMap::new();
    map.insert(
        7,
        CartRecord {
            container: Some(chest),
            locked: true,
            fuel_ms: 0,
            fuse_ms: None,
        },
    );
    let good = codec::encode(&map).unwrap();

    // 非法 locked 字节
    let mut bad_lock = good.clone();
    bad_lock[20] = 2;
    assert!(codec::decode(&bad_lock, &items).is_err());

    // 重复 id
    let mut dup = good.clone();
    dup[8..12].copy_from_slice(&2u32.to_le_bytes());
    dup.extend_from_slice(&good[12..]);
    assert!(codec::decode(&dup, &items).is_err());

    // 数量为 0 / 超出堆叠上限（64）
    let mut zero_cnt = good.clone();
    let tail = zero_cnt.len() - 8;
    zero_cnt[tail..tail + 4].copy_from_slice(&0u32.to_le_bytes());
    assert!(codec::decode(&zero_cnt, &items).is_err());
    let mut over_cnt = good.clone();
    over_cnt[tail..tail + 4].copy_from_slice(&65u32.to_le_bytes());
    assert!(codec::decode(&over_cnt, &items).is_err());

    // MCL1 非法 active 字节
    let mut tickets = TicketHost::default();
    let cfg = BaseLoaderConfig::default();
    let mut loaders = BaseChunkLoaders::with_config(cfg);
    loaders
        .place(BlockPos::new(1, 2, 3), 9, 0, true, &mut tickets)
        .unwrap();
    let mut lbytes = loaders.encode();
    lbytes[12 + 24 + 8] = 2;
    assert!(BaseChunkLoaders::decode(&lbytes, cfg).is_err());

    // PortalTicketConfig::enabled 校验 radius_v
    let bad_portal = PortalTicketConfig {
        radius_v: MAX_TICKET_RADIUS + 1,
        ..PortalTicketConfig::default()
    };
    assert!(!bad_portal.enabled());
}
