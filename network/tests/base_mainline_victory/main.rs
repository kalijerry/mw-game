//! 纯底座（`packs: Some(vec![])`，零可选玩法包）四幕主线端到端通关与重启幂等集成测试。

mod gate;
mod helpers;
mod rig;

use anyhow::{Context, Result};
use mw_coord::Coord;
use mw_mainline::{
    pedestal_positions, portal_pit_cells, sanctum_anchor, void_sanctum_crystal_positions,
    BLOCK_CINDER_PORTAL, BLOCK_RETURN_PORTAL, BLOCK_RIFT_STONE, BLOCK_SANCTUM_PEDESTAL,
    BLOCK_SANCTUM_PEDESTAL_LIT, BLOCK_SANCTUM_PORTAL, CINDER_RIFT_DIM, ENTITY_RIFT_SENTINEL,
    ENTITY_SANCTUM_WARDEN, ITEM_CINDER_SHARD, ITEM_CRYSTAL_SWORD, ITEM_RIFT_DUST,
    ITEM_RIFT_IGNITER, ITEM_RIFT_STONE, ITEM_SANCTUM_KEY, ITEM_SANCTUM_LOCATOR,
    ITEM_SANCTUM_TROPHY, VOID_ARENA_CENTER, VOID_SANCTUM_DIM,
};
use mw_worldgen::dimension::{derive_seed, DimensionId};
use mw_worldgen::mainline_cinder::cinder_citadel_guard_spawns;
use rig::{Rig, SEED};

#[tokio::test]
async fn pure_base_completes_four_acts_and_persists_victory_idempotently() -> Result<()> {
    let rig = Rig::create_and_start().await?;
    let cinder_id = DimensionId::parse(CINDER_RIFT_DIM).unwrap();
    let void_id = DimensionId::parse(VOID_SANCTUM_DIM).unwrap();
    assert!(
        rig.auth.dimensions().is_mounted(&cinder_id),
        "纯底座必须自动挂载 base:cinder_rift"
    );
    assert!(
        rig.auth.dimensions().is_mounted(&void_id),
        "纯底座必须自动挂载 base:void_sanctum"
    );
    let start = rig.join().await?;
    let base: [Coord; 3] = [
        start[0].floor() as Coord + 3,
        start[1].floor() as Coord,
        start[2].floor() as Coord,
    ];
    let (hud0, sum0) = rig.hud().await?;
    assert_eq!(hud0.act, 1);
    assert!(!hud0.victory);
    assert!(sum0.is_none());

    // Act 1 -> 2：准备深晶剑与裂隙门材料，构筑 4×5（四角省略，共 10 块）裂隙门并点燃。
    rig.give(ITEM_CRYSTAL_SWORD, 1).await?;
    rig.give(ITEM_RIFT_IGNITER, 1).await?;
    rig.give(ITEM_RIFT_STONE, 10).await?;
    let mut frame_edges = Vec::new();
    for (u, v) in [
        (1, 0),
        (2, 0),
        (1, 4),
        (2, 4),
        (0, 1),
        (0, 2),
        (0, 3),
        (3, 1),
        (3, 2),
        (3, 3),
    ] {
        let cell = [base[0] + u, base[1] + v, base[2]];
        rig.setblock(cell, BLOCK_RIFT_STONE).await?;
        frame_edges.push(cell);
    }
    for v in 1..=3 {
        for u in 1..=2 {
            rig.setblock([base[0] + u, base[1] + v, base[2]], "base:air")
                .await?;
        }
    }
    rig.select_item(ITEM_RIFT_IGNITER).await?;
    rig.use_block(frame_edges[0], 2).await?;
    assert_eq!(
        rig.block_name_at([base[0] + 1, base[1] + 1, base[2]])
            .await?,
        BLOCK_CINDER_PORTAL
    );
    assert_eq!(rig.hud().await?.0.act, 2);

    // Act 2：进入炽隙维度 -> 验证安全返程门 -> 前往裂隙堡垒击杀炽隙守卫得碎片与裂隙尘。
    let epoch_before_cinder = rig.client.scope().epoch;
    rig.use_block([base[0] + 1, base[1] + 1, base[2]], 2)
        .await?;
    let cinder_feet = rig.join().await?;
    assert_eq!(rig.client.scope().dim.as_str(), CINDER_RIFT_DIM);
    assert!(rig.client.scope().epoch > epoch_before_cinder);
    assert!(
        (cinder_feet[1] - 41.0).abs() <= 1.5,
        "炽隙安全落点异常: {cinder_feet:?}"
    );
    assert_eq!(
        rig.block_name_at([4, 41, 0]).await?,
        BLOCK_CINDER_PORTAL,
        "首次抵达炽隙须补安全返程门"
    );

    let cinder_seed = derive_seed(SEED, &cinder_id);
    let guard_spawn = cinder_citadel_guard_spawns(cinder_seed)[0];
    rig.tp([guard_spawn[0] + 1, guard_spawn[1], guard_spawn[2]])
        .await?;
    let sentinel = rig.find_actor(guard_spawn, ENTITY_RIFT_SENTINEL).await?;
    rig.select_item(ITEM_CRYSTAL_SWORD).await?;
    for hit in 0..4 {
        rig.attack(sentinel.id)
            .await
            .with_context(|| format!("炽隙守卫第 {} 击，出生点 {guard_spawn:?}", hit + 1))?;
        rig.tick(9)?;
    }
    assert!(rig.count_item(ITEM_CINDER_SHARD).await? >= 1);
    assert!(rig.count_item(ITEM_RIFT_DUST).await? >= 1);
    assert_eq!(rig.hud().await?.0.act, 3);
    assert_eq!(rig.count_item("echo_shard").await?, 0);

    // 返回主世界并使用 sanctum_locator 定位圣所。
    rig.tp([2, 41, 0]).await?;
    rig.use_block([4, 41, 0], 2).await?;
    let _ = rig.join().await?;
    assert_eq!(rig.client.scope().dim.as_str(), "base:overworld");

    rig.give(ITEM_SANCTUM_LOCATOR, 1).await?;
    rig.select_item(ITEM_SANCTUM_LOCATOR).await?;
    rig.use_block(frame_edges[0], 2).await?;
    let hud_located = rig.hud().await?.0;
    assert!(
        !hud_located.sanctum_hint.is_empty(),
        "locator 后须更新 sanctum_hint"
    );

    // Act 3：前往真实生成的圣所锚点，用 4 把 sanctum_key 点亮 4 座门座开启 3×3 圣所门。
    let anchor = sanctum_anchor(SEED);
    rig.give(ITEM_SANCTUM_KEY, 4).await?;
    rig.tp([anchor[0], anchor[1] + 1, anchor[2] + 3]).await?;
    let pedestals = pedestal_positions(anchor);
    rig.select_item(ITEM_SANCTUM_KEY).await?;
    for (idx, ped) in pedestals.iter().enumerate() {
        rig.tp([ped[0], ped[1] + 1, ped[2]]).await?;
        assert_eq!(rig.block_name_at(*ped).await?, BLOCK_SANCTUM_PEDESTAL);
        rig.use_block(*ped, 2).await?;
        assert_eq!(rig.block_name_at(*ped).await?, BLOCK_SANCTUM_PEDESTAL_LIT);
        assert_eq!(rig.hud().await?.0.pedestals_lit, (idx + 1) as u8);
    }
    assert_eq!(rig.count_item(ITEM_SANCTUM_KEY).await?, 0);
    assert_eq!(
        rig.block_name_at(anchor).await?,
        BLOCK_SANCTUM_PORTAL,
        "4 座门座全亮后须开启中央 3×3 圣所门"
    );
    assert_eq!(rig.hud().await?.0.act, 4);

    // Act 4：进入终境虚空圣所 -> 验 4 晶柱 75% 减伤与 +2 HP/1000ms 回血 -> 破 4 晶柱 -> 斩首领。
    rig.use_block(anchor, 2).await?;
    let void_feet = rig.join().await?;
    assert_eq!(rig.client.scope().dim.as_str(), VOID_SANCTUM_DIM);
    assert!((void_feet[1] - 65.0).abs() <= 1.5);
    let boss_hud0 = rig.hud().await?.0;
    assert!(boss_hud0.boss_active);
    assert_eq!(boss_hud0.boss_hp, 200);
    assert_eq!(boss_hud0.boss_max_hp, 200);
    assert_eq!(boss_hud0.crystals_alive, 4);

    rig.tp([2, 65, 0]).await?;
    let warden = rig.find_actor([0, 65, 0], ENTITY_SANCTUM_WARDEN).await?;
    rig.select_item(ITEM_CRYSTAL_SWORD).await?;
    rig.attack(warden.id).await.context("晶柱完好时的首击")?;
    assert_eq!(
        rig.hud().await?.0.boss_hp,
        197,
        "晶柱存活时 10 伤害应减免为 3"
    );
    rig.tp([0, 65, 18]).await?;
    rig.tick(20)?;
    assert_eq!(rig.hud().await?.0.boss_hp, 199, "1000ms 后应回血 +2 HP");

    for (idx, crystal) in void_sanctum_crystal_positions(VOID_ARENA_CENTER)
        .into_iter()
        .enumerate()
    {
        rig.tp([crystal[0], 65, crystal[2] + 1]).await?;
        rig.break_block(crystal).await?;
        assert_eq!(rig.hud().await?.0.crystals_alive, (3 - idx) as u8);
    }

    for hit in 1..=25 {
        if !rig.hud().await?.0.boss_active {
            break;
        }
        // 退避和破柱时首领会追击，不能把出生点当作下一击的位置。
        let pos_mm = helpers::warden_position(&rig, warden.id)
            .await
            .with_context(|| format!("破柱后第 {hit} 击定位首领 {}", warden.id))?;
        let [x, y, z] = pos_mm.map(|v| v.div_euclid(1_000));
        let approach = [x + 2, y, z];
        rig.tp(approach).await?;
        rig.attack(warden.id).await.with_context(|| {
            format!("破柱后第 {hit} 击，目标毫米 {pos_mm:?}，落点 {approach:?}")
        })?;
        rig.tp([0, 65, 18]).await?;
        rig.tick(9)?;
    }
    let boss_done = rig.hud().await?.0;
    assert!(!boss_done.boss_active);
    assert_eq!(boss_done.boss_hp, 0);
    assert_eq!(rig.count_item(ITEM_SANCTUM_TROPHY).await?, 1);
    assert_eq!(rig.count_item("echo_shard").await?, 2);
    for cell in portal_pit_cells(VOID_ARENA_CENTER) {
        assert_eq!(rig.block_name_at(cell).await?, BLOCK_RETURN_PORTAL);
    }

    // 踏入/使用归途星门完成通关并返回主世界出生点。
    rig.tp([2, 65, 0])
        .await
        .context("tp before return_portal")?;
    rig.use_block([0, 64, 0], 2).await?;
    let _ = rig.join().await?;
    assert_eq!(rig.client.scope().dim.as_str(), "base:overworld");
    let (hud_win, sum_win) = rig.hud().await?;
    assert!(hud_win.victory);
    assert_eq!(sum_win.map(|s| s.clear_count), Some(1));

    // 落盘、校验 authority-mainline 严格版本 1 JSON、重启幂等且不双发奖。
    let (home, next_op) = rig.save_and_close()?;
    let ledger = helpers::read_ledger_at(&home.path().join("save"))?;
    assert_eq!(ledger.version, 1);
    assert!(ledger.cleared && ledger.trophy_granted && ledger.warden_defeated);
    let rig2 = Rig::start_on(home, next_op).await?;
    let _ = rig2.join().await?;
    let (hud2, sum2) = rig2.hud().await?;
    assert!(hud2.victory);
    assert_eq!(sum2.map(|s| s.clear_count), Some(1));
    assert_eq!(rig2.count_item(ITEM_SANCTUM_TROPHY).await?, 1);
    helpers::repeat_shards(&rig2, base, guard_spawn).await?;
    // 再次进入圣所不重复刷首领，即使人工召唤同种首领再击打也不重复发奖。
    rig2.tp([anchor[0], anchor[1] + 1, anchor[2] + 3])
        .await
        .context("rig2 tp to sanctum")?;
    rig2.use_block(anchor, 2).await?;
    let _ = rig2.join().await?;
    assert!(!rig2.hud().await?.0.boss_active);
    let msg = rig2
        .srv(&format!(
            "/summon {ENTITY_SANCTUM_WARDEN} 0 65 0 persistent"
        ))
        .await?;
    let extra_id: u64 = msg
        .strip_prefix("summoned ")
        .expect("summon reply")
        .parse()?;
    rig2.tp([2, 65, 0])
        .await
        .context("rig2 tp near extra warden")?;
    rig2.select_item(ITEM_CRYSTAL_SWORD).await?;
    rig2.attack(extra_id).await.context("重启后额外守卫")?;
    assert_eq!(rig2.count_item(ITEM_SANCTUM_TROPHY).await?, 1);
    assert_eq!(rig2.hud().await?.1.map(|s| s.clear_count), Some(1));
    assert_eq!(rig2.count_item("echo_shard").await?, 4);
    let _ = rig2.save_and_close()?;
    Ok(())
}

#[tokio::test]
async fn peaceful_prevents_story_hostiles_without_trapping_the_player() -> Result<()> {
    let rig = Rig::create_and_start().await?;
    let start = rig.join().await?;
    let portal = [
        start[0].floor() as Coord + 2,
        start[1].floor() as Coord,
        start[2].floor() as Coord,
    ];
    rig.srv("/difficulty peaceful").await?;
    rig.setblock(portal, BLOCK_SANCTUM_PORTAL).await?;
    let before = rig.client.scope();
    assert!(rig.use_block(portal, 2).await.is_err());
    assert_eq!(
        rig.client.scope().epoch,
        before.epoch,
        "没有换到无出口的圣所"
    );
    assert!(!rig.hud().await?.0.boss_active);
    rig.setblock(portal, BLOCK_CINDER_PORTAL).await?;
    rig.use_block(portal, 2).await?;
    rig.join().await?;
    assert_eq!(rig.client.scope().dim.as_str(), CINDER_RIFT_DIM);
    assert_eq!(rig.block_name_at([4, 41, 0]).await?, BLOCK_CINDER_PORTAL);
    let seed = derive_seed(SEED, &DimensionId::parse(CINDER_RIFT_DIM).unwrap());
    let spawn = cinder_citadel_guard_spawns(seed)[0];
    rig.tp([spawn[0] + 1, spawn[1], spawn[2]]).await?;
    let mut view = mw_network::authority::WildlifeClient::default();
    rig.tick(1)?;
    rig.client
        .fetch_wildlife(
            mw_network::Mode::Tcp,
            &mut view,
            &helpers::chunks_around(spawn, 1),
        )
        .await?;
    let actors = view.view().context("未收到炽隙生物快照")?.actors;
    assert!(actors.iter().all(|a| a.kind != ENTITY_RIFT_SENTINEL));
    Ok(())
}
